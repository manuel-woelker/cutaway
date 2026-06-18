use std::fmt::{Display, Formatter};
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use parking_lot::Mutex;
use tiny_http::{Header, Request, Response, Server};

use crate::api::{Handler, HttpRequest, HttpResult};
use crate::metric::MetricHandle;
use crate::registry::CutawayRegistry;

/// Simple HTTP server backed by a Cutaway handler.
pub struct CutawayServer {
    handler: Handler,
    server: Server,
    request_metrics: Option<RequestMetrics>,
}

/// Shared handle slot used by the built-in server to publish request metrics.
#[derive(Clone, Default)]
pub struct CutawayServerRequestMetrics {
    handle: Arc<Mutex<Option<MetricHandle>>>,
}

/// Errors returned by the built-in Cutaway HTTP server.
#[derive(Debug)]
pub enum CutawayServerError {
    /// The server failed to bind to the configured address.
    Bind(String),

    /// The request body could not be read.
    ReadBody(std::io::Error),

    /// A handler response contained an invalid HTTP header.
    InvalidHeader { name: String, value: String },

    /// The HTTP response could not be sent to the client.
    Respond(std::io::Error),
}

impl Display for CutawayServerError {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bind(message) => write!(f, "failed to bind server: {message}"),
            Self::ReadBody(error) => write!(f, "failed to read request body: {error}"),
            Self::InvalidHeader { name, value } => {
                write!(f, "invalid response header {name}: {value}")
            }
            Self::Respond(error) => write!(f, "failed to send response: {error}"),
        }
    }
}

impl std::error::Error for CutawayServerError {}

impl CutawayServer {
    /// Binds a Cutaway server to an address using the provided handler.
    pub fn bind(address: impl AsRef<str>, handler: Handler) -> Result<Self, CutawayServerError> {
        let server = Server::http(address.as_ref())
            .map_err(|error| CutawayServerError::Bind(error.to_string()))?;

        Ok(Self {
            handler,
            server,
            request_metrics: None,
        })
    }

    /// Binds a Cutaway server and updates a request counter metric when configured.
    pub(crate) fn bind_with_request_metrics(
        address: impl AsRef<str>,
        handler: Handler,
        registry: CutawayRegistry,
        request_metrics: CutawayServerRequestMetrics,
    ) -> Result<Self, CutawayServerError> {
        let server = Server::http(address.as_ref())
            .map_err(|error| CutawayServerError::Bind(error.to_string()))?;

        Ok(Self {
            handler,
            server,
            request_metrics: Some(RequestMetrics {
                registry,
                handle: request_metrics.handle,
                total_requests: Arc::new(AtomicU64::new(0)),
            }),
        })
    }

    /// Runs the server forever on the current thread.
    pub fn run(self) -> Result<(), CutawayServerError> {
        for request in self.server.incoming_requests() {
            serve_request(&self.handler, self.request_metrics.as_ref(), request)?;
        }

        Ok(())
    }

    /// Returns the bound socket address when the server listens on an IP socket.
    pub fn local_addr(&self) -> Option<SocketAddr> {
        self.server.server_addr().to_ip()
    }

    #[cfg(test)]
    fn serve_next_timeout(&self, timeout: std::time::Duration) -> Result<bool, CutawayServerError> {
        let Some(request) = self
            .server
            .recv_timeout(timeout)
            .map_err(CutawayServerError::ReadBody)?
        else {
            return Ok(false);
        };

        serve_request(&self.handler, self.request_metrics.as_ref(), request)?;
        Ok(true)
    }
}

impl CutawayServerRequestMetrics {
    pub(crate) fn set_handle(&self, handle: MetricHandle) {
        *self.handle.lock() = Some(handle);
    }
}

struct RequestMetrics {
    registry: CutawayRegistry,
    handle: Arc<Mutex<Option<MetricHandle>>>,
    total_requests: Arc<AtomicU64>,
}

impl RequestMetrics {
    fn track_request(&self) {
        let total_requests = self.total_requests.fetch_add(1, Ordering::Relaxed) + 1;
        let handle = self.handle.lock().clone();

        if let Some(handle) = handle {
            self.registry
                .update_metrics()
                .set(&handle, total_requests as f64);
        }
    }
}

fn serve_request(
    handler: &Handler,
    request_metrics: Option<&RequestMetrics>,
    mut request: Request,
) -> Result<(), CutawayServerError> {
    if let Some(request_metrics) = request_metrics {
        request_metrics.track_request();
    }

    let method = request.method().as_str().to_string();
    let mut body = String::new();

    request
        .as_reader()
        .read_to_string(&mut body)
        .map_err(CutawayServerError::ReadBody)?;

    let result = handler.handle(HttpRequest {
        method: &method,
        body: &body,
    });

    let response = response_from_result(result)?;
    request
        .respond(response)
        .map_err(CutawayServerError::Respond)
}

fn response_from_result(
    result: HttpResult,
) -> Result<Response<std::io::Cursor<Vec<u8>>>, CutawayServerError> {
    let mut response = Response::from_string(result.body).with_status_code(200);

    for (name, value) in result.headers {
        validate_header(&name, &value)?;

        let header = Header::from_bytes(name.as_bytes(), value.as_bytes())
            .map_err(|_| invalid_header_error(&name, &value))?;

        response.add_header(header);
    }

    Ok(response)
}

fn validate_header(name: &str, value: &str) -> Result<(), CutawayServerError> {
    let valid_name = !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'));
    let valid_value = !value.contains('\r') && !value.contains('\n');

    if valid_name && valid_value {
        Ok(())
    } else {
        Err(invalid_header_error(name, value))
    }
}

fn invalid_header_error(name: &str, value: &str) -> CutawayServerError {
    CutawayServerError::InvalidHeader {
        name: name.to_string(),
        value: value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener, TcpStream};
    use std::thread;
    use std::time::Duration;

    use super::{CutawayServer, CutawayServerError, response_from_result};
    use crate::{Handler, HttpResult};

    #[test]
    fn bind_reports_invalid_addresses() {
        match CutawayServer::bind("not a socket address", Handler::new()) {
            Err(CutawayServerError::Bind(_)) => {}
            Err(error) => panic!("expected bind error, got {error}"),
            Ok(_) => panic!("expected bind error, got server"),
        }
    }

    #[test]
    fn bind_reports_addresses_that_are_already_in_use() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap().to_string();

        match CutawayServer::bind(address, Handler::new()) {
            Err(CutawayServerError::Bind(_)) => {}
            Err(error) => panic!("expected bind error, got {error}"),
            Ok(_) => panic!("expected bind error, got server"),
        }
    }

    #[test]
    fn response_from_result_accepts_valid_headers() {
        let response = response_from_result(HttpResult {
            headers: vec![("content-type".to_string(), "application/json".to_string())],
            body: "{}".to_string(),
        });

        assert!(response.is_ok());
    }

    #[test]
    fn response_from_result_rejects_invalid_header_names() {
        let result = response_from_result(HttpResult {
            headers: vec![("bad header".to_string(), "application/json".to_string())],
            body: "{}".to_string(),
        });

        assert!(matches!(
            result,
            Err(CutawayServerError::InvalidHeader { .. })
        ));
    }

    #[test]
    fn response_from_result_rejects_invalid_header_values() {
        let result = response_from_result(HttpResult {
            headers: vec![("content-type".to_string(), "bad\r\nvalue".to_string())],
            body: "{}".to_string(),
        });

        assert!(matches!(
            result,
            Err(CutawayServerError::InvalidHeader { .. })
        ));
    }

    #[test]
    fn serves_embedded_ui_for_get_requests() {
        let response = serve_http_request("GET /cutaway HTTP/1.1\r\nhost: localhost\r\n\r\n");

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Content-Type: text/html; charset=utf-8"));
        assert!(response.contains("<!doctype html>"));
    }

    #[test]
    fn serves_inventory_for_post_requests() {
        let body = r#"{"type":"getComponentInventory","environment":"test"}"#;
        let response = serve_http_request(&format!(
            "POST /cutaway HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n{}",
            body.len(),
            body
        ));

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains("Content-Type: application/json"));
        assert!(response.contains(r#""error":null"#));
        assert!(response.contains(r#""environment":"test"#));
    }

    #[test]
    fn serves_handler_error_for_invalid_json() {
        let body = "not json";
        let response = serve_http_request(&format!(
            "POST /cutaway HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n{}",
            body.len(),
            body
        ));

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(r#""code":"invalid_request""#));
        assert!(response.contains("invalid request body"));
    }

    #[test]
    fn serves_handler_error_for_unsupported_methods() {
        let response = serve_http_request("PUT /cutaway HTTP/1.1\r\nhost: localhost\r\n\r\n");

        assert!(response.starts_with("HTTP/1.1 200 OK"));
        assert!(response.contains(r#""code":"invalid_request""#));
        assert!(response.contains("unsupported method: PUT"));
    }

    #[test]
    fn serve_next_timeout_reports_when_no_request_arrives() {
        let server = CutawayServer::bind("127.0.0.1:0", Handler::new()).unwrap();

        let served = server
            .serve_next_timeout(Duration::from_millis(10))
            .unwrap();

        assert!(!served);
    }

    fn serve_http_request(raw_request: &str) -> String {
        let server = CutawayServer::bind("127.0.0.1:0", Handler::new()).unwrap();
        let address = server_address(&server);
        let raw_request = raw_request.to_string();

        let client = thread::spawn(move || {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.write_all(raw_request.as_bytes()).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();

            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            response
        });

        assert!(server.serve_next_timeout(Duration::from_secs(2)).unwrap());

        client.join().unwrap()
    }

    fn server_address(server: &CutawayServer) -> SocketAddr {
        server
            .server
            .server_addr()
            .to_ip()
            .expect("server should listen on an IP socket")
    }
}
