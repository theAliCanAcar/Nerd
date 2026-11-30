use super::*;

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub(super) enum SearchKind {
    #[default]
    All,
    Files,
    Folders,
    /// Natural-language smart search query.
    SmartSearch(String),
}

impl SearchKind {
    pub(super) fn label(&self) -> &'static str {
        match self {
            SearchKind::All => "All",
            SearchKind::Files => "Files",
            SearchKind::Folders => "Folders",
            SearchKind::SmartSearch(_) => "Smart",
        }
    }
}

/// Trigger prefix that routes the search box into smart (natural-language) search.
pub(super) const SMART_PREFIX: &str = "/ai ";

/// Parse raw search-box input, detecting the smart-search trigger.
/// Returns the effective query text (trigger stripped) and the kind to use.
/// When no trigger is present, the manually selected `fallback` kind is kept.
pub(super) fn parse_query(input: &str, fallback: &SearchKind) -> (String, SearchKind) {
    let trimmed = input.trim();
    if let Some(rest) = trimmed.strip_prefix(SMART_PREFIX.trim_end())
        && (rest.is_empty() || rest.starts_with(char::is_whitespace))
    {
        let query = rest.trim().to_owned();
        return (query.clone(), SearchKind::SmartSearch(query));
    }
    (trimmed.to_owned(), fallback.clone())
}

#[derive(Default)]
pub(super) struct FileSearch {
    pub(super) open: bool,
    pub(super) focus: bool,
    pub(super) query: String,
    pub(super) kind: SearchKind,
    pub(super) submitted: String,
    pub(super) submitted_kind: SearchKind,
    pub(super) hits: Vec<String>,
    pub(super) selected: usize,
    pub(super) pending: bool,
    /// Query waiting for explicit consent before it is sent to the AI provider.
    pub(super) pending_smart: Option<String>,
    /// Why a smart query could not be sent.
    pub(super) smart_message: Option<String>,
    job: Option<std::sync::mpsc::Receiver<(String, SearchKind, Vec<String>)>>,
}

impl FileSearch {
    pub(super) fn sync(&mut self, ctx: &Context, route: Option<ai::Route>) {
        let (query, kind) = parse_query(&self.query, &self.kind);
        if query == self.submitted && kind == self.submitted_kind {
            return;
        }
        self.submitted = query.clone();
        self.submitted_kind = kind.clone();
        self.hits.clear();
        self.selected = 0;
        self.job = None;
        self.pending = false;
        if matches!(kind, SearchKind::SmartSearch(_)) {
            self.pending_smart = None;
            self.smart_message = None;
            if query.trim().is_empty() {
                return;
            }
            if route.is_some() {
                self.pending_smart = Some(query);
            } else {
                self.smart_message = Some("Smart search needs Ask AI enabled.".to_owned());
            }
            return;
        }
        self.pending_smart = None;
        self.smart_message = None;
        self.start(ctx, query, kind, route);
    }

    pub(super) fn send_smart(&mut self, ctx: &Context, route: Option<ai::Route>, query: String) {
        self.pending_smart = None;
        self.smart_message = None;
        self.start(ctx, query.clone(), SearchKind::SmartSearch(query), route);
    }

    pub(super) fn cancel_smart(&mut self) {
        self.pending_smart = None;
        self.smart_message = None;
    }

    fn start(&mut self, ctx: &Context, query: String, kind: SearchKind, route: Option<ai::Route>) {
        self.hits.clear();
        self.selected = 0;
        self.job = None;
        self.pending = true;
        let ctx = ctx.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let hits = find_paths(&query, &kind, route);
            let _ = tx.send((query, kind, hits));
            ctx.request_repaint();
        });
        self.job = Some(rx);
    }

    pub(super) fn poll(&mut self) {
        let Some(rx) = self.job.take() else {
            return;
        };
        match rx.try_recv() {
            Ok((query, kind, hits)) => {
                if query == self.submitted && kind == self.submitted_kind {
                    self.hits = hits;
                }
                self.pending = false;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                self.job = Some(rx);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.pending = false;
            }
        }
    }
}

fn find_paths(query: &str, kind: &SearchKind, route: Option<ai::Route>) -> Vec<String> {
    if let SearchKind::SmartSearch(text) = kind {
        let query = if text.trim().is_empty() {
            query
        } else {
            text.as_str()
        };
        let Some(route) = route else {
            return Vec::new();
        };
        if query.trim().is_empty() {
            return Vec::new();
        }
        return ai::smart_search_query(&route, query.to_owned())
            .map(|result| result.matches)
            .unwrap_or_default();
    }
    let mut hits = Vec::new();
    #[cfg(target_os = "macos")]
    if let Ok(output) = std::process::Command::new("/usr/bin/mdfind")
        .args(["-name", query])
        .output()
    {
        hits.extend(
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .take(200)
                .map(str::to_owned),
        );
    }
    if query.split_whitespace().nth(1).is_some()
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        phrase_paths(
            &std::path::PathBuf::from(home),
            query,
            kind,
            &mut hits,
            &mut 0,
            0,
        );
    }
    if hits.is_empty()
        && let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))
    {
        walk_paths(&std::path::PathBuf::from(home), query, kind, &mut hits, 0);
    }
    let phrase = query.to_lowercase();
    hits.sort_by(|left, right| {
        name_has_phrase(right, &phrase).cmp(&name_has_phrase(left, &phrase))
    });
    hits.dedup();
    if kind != &SearchKind::All {
        hits.retain(|path| {
            let folder = std::path::Path::new(path).is_dir();
            match kind {
                SearchKind::Folders => folder,
                SearchKind::Files => !folder,
                SearchKind::All | SearchKind::SmartSearch(_) => true,
            }
        });
    }
    hits.truncate(40);
    hits
}

pub(super) fn home_path(path: &str) -> String {
    let Some(home) = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE")) else {
        return path.to_owned();
    };
    let home = home.to_string_lossy();
    path.strip_prefix(home.as_ref())
        .map(|rest| format!("~{rest}"))
        .unwrap_or_else(|| path.to_owned())
}

fn name_has_phrase(path: &str, phrase: &str) -> i32 {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    if name.to_lowercase().contains(phrase) {
        1
    } else {
        0
    }
}

fn phrase_paths(
    dir: &std::path::Path,
    query: &str,
    kind: &SearchKind,
    hits: &mut Vec<String>,
    found: &mut usize,
    depth: usize,
) {
    if depth > 4 || *found >= 40 {
        return;
    }
    let phrase = query.to_lowercase();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let raw = entry.file_name();
        let name = raw.to_string_lossy();
        if name.starts_with('.')
            || matches!(
                name.as_ref(),
                "node_modules" | "Library" | "target" | ".git"
            )
        {
            continue;
        }
        let path = entry.path();
        let is_dir = path.is_dir();
        let allowed = match kind {
            SearchKind::All | SearchKind::SmartSearch(_) => true,
            SearchKind::Files => !is_dir,
            SearchKind::Folders => is_dir,
        };
        if allowed && name.to_lowercase().contains(&phrase) {
            hits.push(path.display().to_string());
            *found += 1;
        }
        if is_dir {
            phrase_paths(&path, query, kind, hits, found, depth + 1);
        }
    }
}

fn walk_paths(
    dir: &std::path::Path,
    query: &str,
    kind: &SearchKind,
    hits: &mut Vec<String>,
    depth: usize,
) {
    if hits.len() >= 40 || depth > 4 {
        return;
    }
    let needle = query.to_lowercase();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if hits.len() >= 40 {
            return;
        }
        let raw = entry.file_name();
        let name = raw.to_string_lossy();
        if name.starts_with('.') || name == "node_modules" || name == "Library" {
            continue;
        }
        let path = entry.path();
        if name.to_lowercase().contains(&needle) {
            let folder = path.is_dir();
            let allowed = match kind {
                SearchKind::All | SearchKind::SmartSearch(_) => true,
                SearchKind::Files => !folder,
                SearchKind::Folders => folder,
            };
            if allowed {
                hits.push(path.display().to_string());
            }
        }
        if path.is_dir() {
            walk_paths(&path, query, kind, hits, depth + 1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn smart_prefix_parses_into_smart_search() {
        let (query, kind) = parse_query("/ai find my invoices from march", &SearchKind::All);
        assert_eq!(query, "find my invoices from march");
        assert_eq!(
            kind,
            SearchKind::SmartSearch("find my invoices from march".to_owned())
        );
    }

    #[test]
    fn smart_prefix_without_query_still_triggers() {
        let (query, kind) = parse_query("/ai", &SearchKind::Files);
        assert_eq!(query, "");
        assert_eq!(kind, SearchKind::SmartSearch(String::new()));
    }

    #[test]
    fn plain_input_keeps_fallback_kind() {
        let (query, kind) = parse_query("report.pdf", &SearchKind::Files);
        assert_eq!(query, "report.pdf");
        assert_eq!(kind, SearchKind::Files);
    }

    #[test]
    fn slash_ai_in_middle_does_not_trigger() {
        let (query, kind) = parse_query("notes /ai later", &SearchKind::All);
        assert_eq!(query, "notes /ai later");
        assert_eq!(kind, SearchKind::All);
    }

    #[test]
    fn similar_prefix_does_not_trigger() {
        let (query, kind) = parse_query("/aidoc.txt", &SearchKind::All);
        assert_eq!(query, "/aidoc.txt");
        assert_eq!(kind, SearchKind::All);
    }

    fn route() -> crate::ai::Route {
        crate::ai::Route {
            endpoint: "http://localhost:11434".to_owned(),
            model: "test-model".to_owned(),
            key: String::new(),
            ollama: true,
        }
    }

    #[test]
    fn smart_query_waits_for_confirmation() {
        let mut search = FileSearch::default();
        let ctx = egui::Context::default();
        search.query = "/ai find invoices".to_owned();
        search.sync(&ctx, Some(route()));
        assert_eq!(search.pending_smart.as_deref(), Some("find invoices"));
        assert!(search.hits.is_empty());
        assert!(!search.pending);
        assert!(search.job.is_none());
    }

    #[test]
    fn smart_query_without_provider_is_not_sent() {
        let mut search = FileSearch::default();
        let ctx = egui::Context::default();
        search.query = "/ai find invoices".to_owned();
        search.sync(&ctx, None);
        assert!(search.pending_smart.is_none());
        assert!(search.smart_message.is_some());
        assert!(search.job.is_none());
    }
}
