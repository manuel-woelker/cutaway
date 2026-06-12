/// Minimal HTTP response representation returned by Cutaway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResult {
    /// HTTP response headers.
    pub headers: Vec<(String, String)>,

    /// Raw JSON response body.
    pub body: String,
}

impl HttpResult {
    /// Creates a JSON response result.
    pub fn json(body: String) -> Self {
        Self {
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body,
        }
    }

    /// Creates an HTML response result.
    pub fn html(body: impl Into<String>) -> Self {
        Self {
            headers: vec![(
                "content-type".to_string(),
                "text/html; charset=utf-8".to_string(),
            )],
            body: body.into(),
        }
    }
}
