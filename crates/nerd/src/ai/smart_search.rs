use super::provider::Route;
#[cfg(not(test))]
use super::provider::request;

/// Structured response returned by the smart-search AI integration.
#[derive(Debug, Clone, PartialEq)]
pub struct SmartSearchResult {
    /// The original natural-language query.
    pub query: String,
    /// Result paths/items extracted from the model response (one per line).
    pub matches: Vec<String>,
    /// Raw model response text.
    pub raw: String,
}

fn build_prompt(query: &str) -> String {
    format!(
        "You are a smart search assistant. Given the user's natural-language search query, \
return the most relevant results as a plain newline-separated list of paths or item names. \
Return only the list, no commentary, no numbering.\n\nQuery: {query}"
    )
}

/// Network send indirection so tests can mock the AI provider without a server.
#[cfg(not(test))]
fn send(route: &Route, prompt: &str) -> Result<String, String> {
    request(route, prompt)
}

#[cfg(test)]
fn send(_route: &Route, _prompt: &str) -> Result<String, String> {
    Ok("src/main.rs\nsrc/lib.rs\nREADME.md".to_string())
}

/// Pass a natural-language smart-search query to the configured AI provider and
/// return a structured result. Callable from the search execution logic.
pub(crate) fn smart_search_query(
    route: &Route,
    query: String,
) -> Result<SmartSearchResult, String> {
    let prompt = build_prompt(&query);
    let raw = send(route, &prompt)?;
    let matches = raw
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(ToOwned::to_owned)
        .collect();
    Ok(SmartSearchResult {
        query,
        matches,
        raw,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_route() -> Route {
        Route {
            endpoint: "http://localhost:11434".to_string(),
            model: "test-model".to_string(),
            key: String::new(),
            ollama: true,
        }
    }

    #[test]
    fn processes_query_and_returns_structured_result() {
        let result = smart_search_query(&test_route(), "find the entry point".to_string())
            .expect("smart search should succeed with mocked provider");
        assert_eq!(result.query, "find the entry point");
        assert_eq!(
            result.matches,
            vec!["src/main.rs", "src/lib.rs", "README.md"]
        );
        assert!(!result.raw.is_empty());
    }

    #[test]
    fn prompt_contains_query() {
        let prompt = build_prompt("locate config file");
        assert!(prompt.contains("locate config file"));
        assert!(prompt.contains("newline-separated"));
    }

    #[test]
    fn empty_lines_are_filtered_from_matches() {
        let raw = "a.rs\n\n  \nb.rs\n";
        let matches: Vec<String> = raw
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(ToOwned::to_owned)
            .collect();
        assert_eq!(matches, vec!["a.rs", "b.rs"]);
    }
}
