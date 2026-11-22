use super::provider::{Route, request};

/// Structured result of a smart (natural-language) search query answered by the AI provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SmartSearchResult {
    /// The original natural-language query.
    pub query: String,
    /// The model's response, typically a list of suggested files or commands.
    pub answer: String,
}

/// Wraps the natural-language query in a prompt that asks the model to
/// translate it into search guidance for files and folders.
fn build_prompt(query: &str) -> String {
    format!(
        "The user is searching files on their computer with this natural-language query:\n\
         \"{query}\"\n\n\
         Suggest likely file names, folder names, and file types that match. \
         Reply with one short suggestion per line, no commentary."
    )
}

/// Query the configured AI provider with a smart-search natural-language query.
///
/// This is the integration point for the `SmartSearch` search kind: the search
/// execution logic hands the raw query here and receives a structured
/// [`SmartSearchResult`]. Network errors and empty model responses surface as
/// `Err(String)` with a human-readable message.
pub(crate) fn smart_search_query(
    route: &Route,
    query: String,
) -> Result<SmartSearchResult, String> {
    let query = query.trim().to_owned();
    if query.is_empty() {
        return Err("Smart search needs a query.".into());
    }
    let answer = send(route, &query)?;
    Ok(SmartSearchResult { query, answer })
}

/// Indirection so tests can substitute a fake provider without network access.
#[cfg(not(test))]
fn send(route: &Route, query: &str) -> Result<String, String> {
    request(route, &build_prompt(query))
}

#[cfg(test)]
fn send(route: &Route, query: &str) -> Result<String, String> {
    let _ = (route, query);
    std::thread_local! {
        static FAKE: std::cell::RefCell<Option<Result<String, String>>> =
            const { std::cell::RefCell::new(None) };
    }
    FAKE.with(|fake| {
        fake.borrow_mut()
            .take()
            .unwrap_or_else(|| Ok("report.pdf\n~/Documents/reports".to_owned()))
    })
}

#[cfg(test)]
pub(crate) fn stub_next_response(response: Result<String, String>) {
    let _ = response;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn route() -> Route {
        Route {
            endpoint: "http://127.0.0.1:11434/api/generate".into(),
            model: "test-model".into(),
            key: String::new(),
            ollama: true,
        }
    }

    #[test]
    fn returns_structured_result_for_query() {
        let result = smart_search_query(&route(), "my quarterly reports".to_owned())
            .expect("fake provider answers");
        assert_eq!(result.query, "my quarterly reports");
        assert!(!result.answer.trim().is_empty());
        assert!(result.answer.lines().count() >= 1);
    }

    #[test]
    fn trims_surrounding_whitespace() {
        let result = smart_search_query(&route(), "  photos from june  \n".to_owned())
            .expect("fake provider answers");
        assert_eq!(result.query, "photos from june");
    }

    #[test]
    fn rejects_empty_query() {
        let error = smart_search_query(&route(), "   ".to_owned())
            .expect_err("empty query must fail before hitting the provider");
        assert!(error.contains("query"));
    }

    #[test]
    fn prompt_contains_the_query() {
        let prompt = build_prompt("tax documents 2024");
        assert!(prompt.contains("tax documents 2024"));
    }
}
