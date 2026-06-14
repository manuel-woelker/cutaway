use crate::registry::{ComponentDescription, CutawayRegistry, DependencyDescription};

#[cfg(feature = "server")]
use crate::{CutawayServer, CutawayServerError, Handler};

#[cfg(feature = "server")]
use std::net::SocketAddr;

#[cfg(feature = "server")]
use std::thread::{self, JoinHandle};

/// Creates a builder for initializing Cutaway in an embedding application.
pub fn init() -> CutawayBuilder {
    CutawayBuilder::new()
}

/// Builder for Cutaway runtime initialization.
pub struct CutawayBuilder {
    register_self: bool,
    #[cfg(feature = "server")]
    http_port: Option<u16>,
}

impl Default for CutawayBuilder {
    fn default() -> Self {
        Self::new()
    }
}

impl CutawayBuilder {
    /// Creates a builder for a runtime with an implicit component registry.
    pub fn new() -> Self {
        Self {
            register_self: false,
            #[cfg(feature = "server")]
            http_port: None,
        }
    }

    /// Registers Cutaway's own runtime components during initialization.
    pub fn register_self(mut self) -> Self {
        self.register_self = true;
        self
    }

    /// Enables the built-in HTTP server on `127.0.0.1:{port}`.
    #[cfg(feature = "server")]
    pub fn with_http_server(mut self, port: u16) -> Self {
        self.http_port = Some(port);
        self
    }

    /// Starts the configured Cutaway runtime.
    pub fn start(self) -> Result<Cutaway, CutawayInitError> {
        let registry = CutawayRegistry::default();

        #[cfg(feature = "server")]
        let http_server = self
            .http_port
            .map(|port| start_http_server(registry.clone(), port))
            .transpose()?;

        let cutaway = Cutaway {
            registry,
            #[cfg(feature = "server")]
            http_server,
        };

        if self.register_self {
            cutaway.register_self_components();
        }

        Ok(cutaway)
    }
}

/// Initialized Cutaway runtime.
pub struct Cutaway {
    registry: CutawayRegistry,
    #[cfg(feature = "server")]
    http_server: Option<CutawayHttpServer>,
}

impl Cutaway {
    /// Registers a component in the runtime registry.
    pub fn register_component(&self, f: impl FnOnce(&mut ComponentDescription)) {
        self.registry.register_component(f);
    }

    /// Registers a dependency edge in the runtime registry.
    pub fn register_dependency(&self, f: impl FnOnce(&mut DependencyDescription)) {
        self.registry.register_dependency(f);
    }

    /// Returns the registry used by the runtime.
    pub fn registry(&self) -> CutawayRegistry {
        self.registry.clone()
    }

    fn register_self_components(&self) {
        self.register_component(|component| {
            component.set_id("cutaway");
            component.set_name("Cutaway");
            component.set_status("healthy");
            component.set_description("Inspects and serves component inventory for this process.");
            component.add_tag("cutaway");
            component.add_tag("runtime");
            component.set_level(0);
            component.set_key_configuration("version", env!("CARGO_PKG_VERSION"));
            component.set_configuration("registry", "implicit");
            component.set_configuration("selfRegistration", "enabled");
        });

        self.register_component(|component| {
            component.set_id("cutaway-registry");
            component.set_name("Cutaway Registry");
            component.set_status("healthy");
            component.set_description("Stores component descriptions and dependency edges.");
            component.add_tag("cutaway");
            component.add_tag("registry");
            component.set_level(1);
            component.set_configuration("storage", "in-memory");
            component.set_configuration("sharing", "cloneable-handle");
            component.set_configuration("synchronization", "rwlock");
        });

        self.register_dependency(|dependency| {
            dependency.set_from("cutaway");
            dependency.set_to("cutaway-registry");
            dependency.set_label("stores inventory");
        });

        #[cfg(feature = "server")]
        if let Some(address) = self.http_server_address() {
            self.register_component(|component| {
                component.set_id("cutaway-http-server");
                component.set_name("Cutaway HTTP Server");
                component.set_status("healthy");
                component.set_description("Serves the Cutaway UI and component inventory API.");
                component.add_tag("cutaway");
                component.add_tag("http");
                component.set_level(1);
                component.set_configuration("address", address.to_string());
                component.set_configuration("bindAddress", address.ip().to_string());
                component.set_configuration("port", address.port().to_string());
                component.set_configuration("path", "/cutaway");
                component.set_key_configuration("url", format!("http://{address}/cutaway"));
            });

            self.register_dependency(|dependency| {
                dependency.set_from("cutaway");
                dependency.set_to("cutaway-http-server");
                dependency.set_label("serves UI and API");
            });

            self.register_dependency(|dependency| {
                dependency.set_from("cutaway-http-server");
                dependency.set_to("cutaway-registry");
                dependency.set_label("reads inventory");
            });
        }
    }

    /// Returns the bound HTTP server address when the server is enabled.
    #[cfg(feature = "server")]
    pub fn http_server_address(&self) -> Option<SocketAddr> {
        self.http_server
            .as_ref()
            .and_then(CutawayHttpServer::address)
    }

    /// Waits for the background HTTP server thread to exit.
    #[cfg(feature = "server")]
    pub fn wait_for_http_server(self) -> Result<(), CutawayInitError> {
        let Some(http_server) = self.http_server else {
            return Ok(());
        };

        http_server.join()
    }
}

#[cfg(feature = "server")]
struct CutawayHttpServer {
    address: Option<SocketAddr>,
    thread: JoinHandle<Result<(), CutawayServerError>>,
}

#[cfg(feature = "server")]
impl CutawayHttpServer {
    fn address(&self) -> Option<SocketAddr> {
        self.address
    }

    fn join(self) -> Result<(), CutawayInitError> {
        self.thread
            .join()
            .map_err(|_| CutawayInitError::HttpServerThreadPanicked)?
            .map_err(CutawayInitError::HttpServer)
    }
}

/// Errors returned while initializing or waiting on the Cutaway runtime.
#[derive(Debug)]
pub enum CutawayInitError {
    /// The built-in HTTP server failed.
    #[cfg(feature = "server")]
    HttpServer(CutawayServerError),

    /// The built-in HTTP server thread panicked.
    #[cfg(feature = "server")]
    HttpServerThreadPanicked,
}

impl std::fmt::Display for CutawayInitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            #[cfg(feature = "server")]
            Self::HttpServer(error) => write!(f, "HTTP server failed: {error}"),
            #[cfg(feature = "server")]
            Self::HttpServerThreadPanicked => write!(f, "HTTP server thread panicked"),
            #[cfg(not(feature = "server"))]
            _ => write!(f, "Cutaway initialization failed"),
        }
    }
}

impl std::error::Error for CutawayInitError {}

#[cfg(feature = "server")]
fn start_http_server(
    registry: CutawayRegistry,
    port: u16,
) -> Result<CutawayHttpServer, CutawayInitError> {
    let address = format!("127.0.0.1:{port}");
    let server = CutawayServer::bind(address, Handler::with_registry(registry))
        .map_err(CutawayInitError::HttpServer)?;
    let address = server.local_addr();
    let thread = thread::spawn(move || server.run());

    Ok(CutawayHttpServer { address, thread })
}

#[cfg(test)]
mod tests {
    use super::init;

    #[test]
    fn creates_a_registry_without_starting_services() {
        let runtime = init().start().unwrap();

        runtime.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");
        });

        let inventory = runtime.registry().component_inventory("test", false, false);

        assert_eq!(inventory.components[0].id, "api-gateway");
    }

    #[test]
    fn creates_a_shared_registry_for_the_runtime() {
        let runtime = init().start().unwrap();
        let registry = runtime.registry();

        runtime.register_component(|component| {
            component.set_id("component-catalog");
            component.set_name("Component Catalog");
        });

        let inventory = registry.component_inventory("test", false, false);

        assert_eq!(inventory.components[0].id, "component-catalog");
    }

    #[test]
    fn register_self_adds_cutaway_and_registry_components() {
        let runtime = init().register_self().start().unwrap();
        let inventory = runtime.registry().component_inventory("test", false, true);
        let component_ids: Vec<_> = inventory
            .components
            .iter()
            .map(|component| component.id.as_str())
            .collect();
        let cutaway = inventory
            .components
            .iter()
            .find(|component| component.id == "cutaway")
            .expect("self inventory should include Cutaway");
        let registry = inventory
            .components
            .iter()
            .find(|component| component.id == "cutaway-registry")
            .expect("self inventory should include the registry");

        assert!(component_ids.contains(&"cutaway"));
        assert!(component_ids.contains(&"cutaway-registry"));
        assert!(!component_ids.contains(&"cutaway-http-server"));
        assert_eq!(
            cutaway
                .configuration
                .as_ref()
                .and_then(|configuration| configuration.get("registry")),
            Some(&"implicit".to_string())
        );
        assert_eq!(
            cutaway
                .key_configuration
                .as_ref()
                .and_then(|configuration| configuration.get("version")),
            Some(&env!("CARGO_PKG_VERSION").to_string())
        );
        assert_eq!(
            registry
                .configuration
                .as_ref()
                .and_then(|configuration| configuration.get("storage")),
            Some(&"in-memory".to_string())
        );
        assert!(inventory.dependencies.iter().any(|dependency| {
            dependency.from == "cutaway" && dependency.to == "cutaway-registry"
        }));
    }

    #[cfg(feature = "server")]
    mod server_tests {
        use std::io::{Read, Write};
        use std::net::{TcpListener, TcpStream};

        use super::init;
        use crate::CutawayInitError;

        #[test]
        fn starts_http_server_on_configured_port() {
            let runtime = init().with_http_server(0).start().unwrap();
            runtime.register_component(|component| {
                component.set_id("api-gateway");
                component.set_name("API Gateway");
            });

            let address = runtime
                .http_server_address()
                .expect("HTTP server should have a socket address");
            let body = r#"{"type":"getComponentInventory","environment":"test"}"#;
            let response = send_raw_request(
                address,
                &format!(
                    "POST /cutaway HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n{}",
                    body.len(),
                    body
                ),
            );

            assert!(response.starts_with("HTTP/1.1 200 OK"));
            assert!(response.contains(r#""id":"api-gateway""#));
        }

        #[test]
        fn reports_http_server_bind_errors() {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let port = listener.local_addr().unwrap().port();

            let result = init().with_http_server(port).start();

            assert!(matches!(result, Err(CutawayInitError::HttpServer(_))));
        }

        #[test]
        fn register_self_adds_http_server_when_configured() {
            let runtime = init().register_self().with_http_server(0).start().unwrap();
            let address = runtime
                .http_server_address()
                .expect("HTTP server should have a socket address");
            let inventory = runtime.registry().component_inventory("test", false, true);
            let server = inventory
                .components
                .iter()
                .find(|component| component.id == "cutaway-http-server")
                .expect("self inventory should include the HTTP server");

            assert_eq!(
                server
                    .configuration
                    .as_ref()
                    .and_then(|configuration| configuration.get("address")),
                Some(&address.to_string())
            );
            assert_eq!(
                server
                    .configuration
                    .as_ref()
                    .and_then(|configuration| configuration.get("path")),
                Some(&"/cutaway".to_string())
            );
            assert_eq!(
                server
                    .key_configuration
                    .as_ref()
                    .and_then(|configuration| configuration.get("url")),
                Some(&format!("http://{address}/cutaway"))
            );
            assert!(inventory.dependencies.iter().any(|dependency| {
                dependency.from == "cutaway-http-server" && dependency.to == "cutaway-registry"
            }));
        }

        fn send_raw_request(address: std::net::SocketAddr, raw_request: &str) -> String {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.write_all(raw_request.as_bytes()).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();

            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            response
        }
    }
}
