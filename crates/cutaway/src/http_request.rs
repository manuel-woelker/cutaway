/// Minimal HTTP request representation handled by Cutaway.
#[derive(Debug, Clone, Copy)]
pub struct HttpRequest<'a> {
    /// HTTP method, such as GET or POST.
    pub method: &'a str,

    /// Raw JSON request body.
    pub body: &'a str,
}
