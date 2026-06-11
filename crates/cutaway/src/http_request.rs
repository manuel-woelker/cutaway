/// Minimal HTTP request representation handled by Cutaway.
#[derive(Debug, Clone, Copy)]
pub struct HttpRequest<'a> {
    /// Raw JSON request body.
    pub body: &'a str,
}
