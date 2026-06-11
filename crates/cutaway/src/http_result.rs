/// Minimal HTTP response representation returned by Cutaway.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResult {
    /// Raw JSON response body.
    pub body: String,
}
