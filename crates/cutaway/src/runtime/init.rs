use std::path::PathBuf;

use crate::registry::{ComponentDescription, CutawayRegistry, DependencyDescription};
use crate::task::{TaskPersistenceConfig, TaskPersistenceError, TaskPersistenceSink};

#[cfg(feature = "server")]
use crate::api::Handler;
#[cfg(feature = "server")]
use crate::runtime::server::{CutawayServer, CutawayServerError, CutawayServerRequestMetrics};

use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex as StdMutex};
use std::thread;
use std::time::Duration;

use parking_lot::Mutex as ParkingMutex;

#[cfg(feature = "server")]
use std::net::SocketAddr;

#[cfg(feature = "server")]
use std::thread::JoinHandle;

/// Creates a builder for initializing Cutaway in an embedding application.
pub fn init() -> CutawayBuilder {
    CutawayBuilder::new()
}

/// Builder for Cutaway runtime initialization.
pub struct CutawayBuilder {
    register_self: bool,
    task_persistence: Option<TaskPersistenceConfig>,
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
            task_persistence: None,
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

    /// Persists task execution events to daily redb shards under `directory`.
    pub fn persist_tasks_to_disk(mut self, directory: impl Into<PathBuf>) -> Self {
        self.task_persistence = Some(TaskPersistenceConfig::disk(directory));
        self
    }

    /// Configures task execution persistence.
    pub fn with_task_persistence(mut self, config: TaskPersistenceConfig) -> Self {
        self.task_persistence = Some(config);
        self
    }

    /// Starts the configured Cutaway runtime.
    pub fn start(self) -> Result<Cutaway, CutawayInitError> {
        let registry = match self.task_persistence {
            Some(config) => {
                let (persistence, channel_capacity) = config.into_persistence()?;
                CutawayRegistry::with_task_persistence(TaskPersistenceSink::start(
                    persistence,
                    channel_capacity,
                ))?
            }
            None => CutawayRegistry::default(),
        };

        #[cfg(feature = "server")]
        let http_server = self
            .http_port
            .map(|port| {
                let request_metrics = CutawayServerRequestMetrics::default();
                start_http_server(registry.clone(), port, request_metrics)
            })
            .transpose()?;

        let cutaway = Cutaway {
            inner: Arc::new(CutawayInner {
                registry,
                periodic_tasks: ParkingMutex::new(Vec::new()),
                #[cfg(feature = "server")]
                http_server: ParkingMutex::new(http_server),
            }),
        };

        if self.register_self {
            cutaway.register_self_components();
        }

        Ok(cutaway)
    }
}

/// Initialized Cutaway runtime.
#[derive(Clone)]
pub struct Cutaway {
    inner: Arc<CutawayInner>,
}

struct CutawayInner {
    registry: CutawayRegistry,
    periodic_tasks: ParkingMutex<Vec<CutawayPeriodicTask>>,
    #[cfg(feature = "server")]
    http_server: ParkingMutex<Option<CutawayHttpServer>>,
}

impl Cutaway {
    /// Registers a component in the runtime registry.
    pub fn register_component<R>(&self, f: impl FnOnce(&mut ComponentDescription) -> R) -> R {
        self.inner.registry.register_component(f)
    }

    /// Returns a guard for batching metric value updates.
    pub fn update_metrics(&self) -> crate::MetricsUpdate {
        self.inner.registry.update_metrics()
    }

    /// Runs a periodic task until the Cutaway runtime is dropped.
    pub fn every(&self, interval: Duration, task: impl Fn() + Send + 'static) {
        let stop = Arc::new((StdMutex::new(false), Condvar::new()));
        let thread_stop = Arc::clone(&stop);

        let thread = thread::spawn(move || {
            loop {
                let _ = panic::catch_unwind(AssertUnwindSafe(&task));

                let (lock, cvar) = &*thread_stop;
                let stop = lock.lock().expect("periodic task stop lock was poisoned");
                let (stop, _) = cvar
                    .wait_timeout_while(stop, interval, |stop| !*stop)
                    .expect("periodic task stop lock was poisoned");

                if *stop {
                    break;
                }
            }
        });

        self.inner.periodic_tasks.lock().push(CutawayPeriodicTask {
            stop,
            thread: Some(thread),
        });
    }

    /// Registers a dependency edge in the runtime registry.
    pub fn register_dependency(&self, f: impl FnOnce(&mut DependencyDescription)) {
        self.inner.registry.register_dependency(f);
    }

    /// Returns the registry used by the runtime.
    pub fn registry(&self) -> CutawayRegistry {
        self.inner.registry.clone()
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
        });

        self.register_component(|component| {
            component.set_id("cutaway-registry");
            component.set_name("Cutaway Registry");
            component.set_status("healthy");
            component.set_description("Stores component descriptions and dependency edges.");
            component.add_tag("cutaway");
            component.add_tag("registry");
            component.set_level(1);
        });

        self.register_dependency(|dependency| {
            dependency.set_from("cutaway");
            dependency.set_to("cutaway-registry");
            dependency.set_label("stores inventory");
        });

        let dropped_metric_events = self.register_component(|component| {
            component.set_id("cutaway-metrics");
            component.set_name("Cutaway Metrics");
            component.set_status("healthy");
            component.set_description("Tracks Cutaway's own metric collection pipeline.");
            component.add_tag("cutaway");
            component.add_tag("metrics");
            component.set_level(1);
            component.register_metric(|metric| {
                metric.set_id("cutaway-metrics.events.dropped");
                metric.set_label("Dropped metric events");
                metric.set_description(
                    "Metric update batches dropped because the update queue was full.",
                );
                metric.set_unit("events");
            })
        });
        self.inner
            .registry
            .set_dropped_metric_events_metric(dropped_metric_events);

        self.register_dependency(|dependency| {
            dependency.set_from("cutaway");
            dependency.set_to("cutaway-metrics");
            dependency.set_label("tracks metrics");
        });

        let dropped_task_persistence_events = self.register_component(|component| {
            component.set_id("cutaway-tasks");
            component.set_name("Cutaway Tasks");
            component.set_status("healthy");
            component.set_description("Tracks Cutaway's task execution pipeline.");
            component.add_tag("cutaway");
            component.add_tag("tasks");
            component.set_level(1);
            component.register_metric(|metric| {
                metric.set_id("cutaway-tasks.persistence.events.dropped");
                metric.set_label("Dropped task persistence events");
                metric.set_description(
                    "Task persistence events dropped because the update queue was full.",
                );
                metric.set_unit("events");
            })
        });
        let registry = self.inner.registry.clone();
        self.every(Duration::from_millis(100), move || {
            let dropped_events = registry.dropped_task_persistence_events();
            registry
                .update_metrics()
                .set(&dropped_task_persistence_events, dropped_events as f64);
        });

        self.register_dependency(|dependency| {
            dependency.set_from("cutaway");
            dependency.set_to("cutaway-tasks");
            dependency.set_label("tracks tasks");
        });

        #[cfg(feature = "server")]
        if let Some(address) = self.http_server_address() {
            let request_count = self.register_component(|component| {
                component.set_id("cutaway-http-server");
                component.set_name("Cutaway HTTP Server");
                component.set_status("healthy");
                component.set_description("Serves the Cutaway UI and component inventory API.");
                component.add_tag("cutaway");
                component.add_tag("http");
                component.set_level(1);
                component.set_key_configuration("url", format!("http://{address}/cutaway"));
                component.register_metric(|metric| {
                    metric.set_id("cutaway-http-server.requests.total");
                    metric.set_label("Total requests");
                    metric.set_description("Total HTTP requests handled by the Cutaway server.");
                    metric.set_unit("requests");
                })
            });

            if let Some(http_server) = self.inner.http_server.lock().as_ref() {
                http_server.set_request_count_metric(request_count);
            }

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
        self.inner
            .http_server
            .lock()
            .as_ref()
            .and_then(CutawayHttpServer::address)
    }

    /// Waits for the background HTTP server thread to exit.
    #[cfg(feature = "server")]
    pub fn wait_for_http_server(self) -> Result<(), CutawayInitError> {
        let Some(http_server) = self.inner.http_server.lock().take() else {
            return Ok(());
        };

        http_server.join()
    }
}

impl Drop for CutawayInner {
    fn drop(&mut self) {
        for mut task in self.periodic_tasks.lock().drain(..) {
            let (lock, cvar) = &*task.stop;
            *lock.lock().expect("periodic task stop lock was poisoned") = true;
            cvar.notify_all();

            if let Some(thread) = task.thread.take() {
                let _ = thread.join();
            }
        }
    }
}

struct CutawayPeriodicTask {
    stop: Arc<(StdMutex<bool>, Condvar)>,
    thread: Option<thread::JoinHandle<()>>,
}

#[cfg(feature = "server")]
struct CutawayHttpServer {
    address: Option<SocketAddr>,
    request_metrics: CutawayServerRequestMetrics,
    thread: JoinHandle<Result<(), CutawayServerError>>,
}

#[cfg(feature = "server")]
impl CutawayHttpServer {
    fn address(&self) -> Option<SocketAddr> {
        self.address
    }

    fn set_request_count_metric(&self, handle: crate::metric::MetricHandle) {
        self.request_metrics.set_handle(handle);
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
    /// Task execution persistence failed during initialization.
    TaskPersistence(TaskPersistenceError),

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
            Self::TaskPersistence(error) => write!(f, "task persistence failed: {error}"),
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

impl From<TaskPersistenceError> for CutawayInitError {
    fn from(value: TaskPersistenceError) -> Self {
        Self::TaskPersistence(value)
    }
}

#[cfg(feature = "server")]
fn start_http_server(
    registry: CutawayRegistry,
    port: u16,
    request_metrics: CutawayServerRequestMetrics,
) -> Result<CutawayHttpServer, CutawayInitError> {
    let address = format!("127.0.0.1:{port}");
    let server = CutawayServer::bind_with_request_metrics(
        address,
        Handler::with_registry(registry.clone()),
        registry,
        request_metrics.clone(),
    )
    .map_err(CutawayInitError::HttpServer)?;
    let address = server.local_addr();
    let thread = thread::spawn(move || server.run());

    Ok(CutawayHttpServer {
        address,
        request_metrics,
        thread,
    })
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::thread;
    use std::time::{Duration, Instant};

    use super::init;

    #[test]
    fn creates_a_registry_without_starting_services() {
        let runtime = init().start().unwrap();

        runtime.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");
        });

        let inventory = runtime
            .registry()
            .component_inventory("test", false, true, false);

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

        let inventory = registry.component_inventory("test", false, true, false);

        assert_eq!(inventory.components[0].id, "component-catalog");
    }

    #[test]
    fn cloned_runtime_handles_share_inner_state() {
        let runtime = init().start().unwrap();
        let cloned = runtime.clone();

        cloned.register_component(|component| {
            component.set_id("component-catalog");
            component.set_name("Component Catalog");
        });

        let inventory = runtime
            .registry()
            .component_inventory("test", false, true, false);

        assert_eq!(inventory.components[0].id, "component-catalog");
    }

    #[test]
    fn register_self_adds_cutaway_and_registry_components() {
        let runtime = init().register_self().start().unwrap();
        let inventory = runtime
            .registry()
            .component_inventory("test", true, true, true);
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

        assert!(component_ids.contains(&"cutaway"));
        assert!(component_ids.contains(&"cutaway-registry"));
        assert!(component_ids.contains(&"cutaway-metrics"));
        assert!(component_ids.contains(&"cutaway-tasks"));
        assert!(!component_ids.contains(&"cutaway-http-server"));
        assert_eq!(
            cutaway
                .configuration
                .as_ref()
                .map(std::collections::BTreeMap::len),
            Some(1)
        );
        assert_eq!(
            cutaway
                .key_configuration
                .as_ref()
                .and_then(|configuration| configuration.get("version")),
            Some(&env!("CARGO_PKG_VERSION").to_string())
        );
        assert!(inventory.dependencies.iter().any(|dependency| {
            dependency.from == "cutaway" && dependency.to == "cutaway-registry"
        }));
        assert!(inventory.dependencies.iter().any(|dependency| {
            dependency.from == "cutaway" && dependency.to == "cutaway-metrics"
        }));
        assert!(inventory.dependencies.iter().any(|dependency| {
            dependency.from == "cutaway" && dependency.to == "cutaway-tasks"
        }));
        let metrics = inventory
            .components
            .iter()
            .find(|component| component.id == "cutaway-metrics")
            .expect("self inventory should include Cutaway metrics");
        assert_eq!(
            metrics
                .metrics
                .as_ref()
                .and_then(|metrics| metrics.first())
                .map(|metric| metric.id.as_str()),
            Some("cutaway-metrics.events.dropped")
        );
        let tasks = inventory
            .components
            .iter()
            .find(|component| component.id == "cutaway-tasks")
            .expect("self inventory should include Cutaway tasks");
        assert_eq!(
            tasks
                .metrics
                .as_ref()
                .and_then(|metrics| metrics.first())
                .map(|metric| metric.id.as_str()),
            Some("cutaway-tasks.persistence.events.dropped")
        );
    }

    #[test]
    fn persists_task_executions_to_disk_across_runtime_restarts() {
        let directory = test_directory("runtime-task-persistence");

        {
            let runtime = init().persist_tasks_to_disk(&directory).start().unwrap();
            let task = runtime.register_component(|component| {
                component.set_id("api-gateway");
                component.set_name("API Gateway");
                component.register_task(|task| {
                    task.set_id("api-gateway.http.request");
                    task.set_label("HTTP request");
                })
            });

            {
                let mut execution = task.begin_execution();
                execution.set_parameter("method", "GET");
                execution.finish_success();
            }
        }

        let runtime = init().persist_tasks_to_disk(&directory).start().unwrap();
        let snapshot = runtime
            .registry()
            .task_execution_snapshot(&[], &[], None, None);

        assert_eq!(snapshot.executions.len(), 1);
        assert_eq!(snapshot.executions[0].task_id, "api-gateway.http.request");
        assert_eq!(
            snapshot.executions[0].outcome,
            Some(crate::TaskExecutionOutcome::Success)
        );

        let _ = std::fs::remove_dir_all(directory);
    }

    #[test]
    fn periodic_tasks_can_update_metric_handles() {
        let runtime = init().start().unwrap();
        let registry = runtime.registry();
        let requests = runtime.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");

            component.register_metric(|metric| {
                metric.set_id("api-gateway.requests");
                metric.set_label("Traffic");
                metric.set_description("Requests handled per minute.");
                metric.set_unit("rpm");
            })
        });

        let task_registry = registry.clone();
        runtime.every(Duration::from_millis(5), move || {
            task_registry.update_metrics().set(&requests, 42.0);
        });

        let deadline = Instant::now() + Duration::from_millis(100);

        loop {
            let snapshot = registry.metric_snapshot(&["api-gateway".into()], &[]);

            if snapshot.values.first().map(|sample| sample.value) == Some(42.0) {
                break;
            }

            assert!(
                Instant::now() < deadline,
                "periodic task did not update the metric handle"
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn periodic_task_panics_do_not_stop_later_ticks() {
        let runtime = init().start().unwrap();
        let ticks = Arc::new(AtomicUsize::new(0));
        let task_ticks = Arc::clone(&ticks);

        runtime.every(Duration::from_millis(5), move || {
            let tick = task_ticks.fetch_add(1, Ordering::Relaxed);

            assert!(tick != 0, "first tick fails");
        });

        let deadline = Instant::now() + Duration::from_millis(100);

        while ticks.load(Ordering::Relaxed) < 2 {
            assert!(
                Instant::now() < deadline,
                "periodic task did not continue after panic"
            );
            thread::sleep(Duration::from_millis(5));
        }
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
            let inventory = runtime
                .registry()
                .component_inventory("test", true, true, true);
            let server = inventory
                .components
                .iter()
                .find(|component| component.id == "cutaway-http-server")
                .expect("self inventory should include the HTTP server");

            assert_eq!(
                server
                    .configuration
                    .as_ref()
                    .map(std::collections::BTreeMap::len),
                Some(1)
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
            assert_eq!(
                server
                    .metrics
                    .as_ref()
                    .and_then(|metrics| metrics.first())
                    .map(|metric| metric.id.as_str()),
                Some("cutaway-http-server.requests.total")
            );
        }

        #[test]
        fn http_server_tracks_total_requests() {
            let runtime = init().register_self().with_http_server(0).start().unwrap();
            let address = runtime
                .http_server_address()
                .expect("HTTP server should have a socket address");
            let metric_request =
                r#"{"type":"getMetricValues","metricIds":["cutaway-http-server.requests.total"]}"#;

            send_raw_request(address, "GET /cutaway HTTP/1.1\r\nhost: localhost\r\n\r\n");
            let deadline = std::time::Instant::now() + std::time::Duration::from_millis(100);

            loop {
                let response = send_raw_request(
                    address,
                    &format!(
                        "POST /cutaway HTTP/1.1\r\nhost: localhost\r\ncontent-length: {}\r\n\r\n{}",
                        metric_request.len(),
                        metric_request
                    ),
                );

                assert!(response.starts_with("HTTP/1.1 200 OK"));

                if request_count_metric_value(&response).is_some_and(|value| value >= 2.0) {
                    break;
                }

                assert!(
                    std::time::Instant::now() < deadline,
                    "HTTP server request metric was not updated before timeout"
                );
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
        }

        fn send_raw_request(address: std::net::SocketAddr, raw_request: &str) -> String {
            let mut stream = TcpStream::connect(address).unwrap();
            stream.write_all(raw_request.as_bytes()).unwrap();
            stream.shutdown(std::net::Shutdown::Write).unwrap();

            let mut response = String::new();
            stream.read_to_string(&mut response).unwrap();
            response
        }

        fn request_count_metric_value(response: &str) -> Option<f64> {
            let body = response.split("\r\n\r\n").nth(1)?;
            let body: serde_json::Value = serde_json::from_str(body).ok()?;

            body["data"]["values"]
                .as_array()?
                .iter()
                .find(|value| {
                    value["metricId"].as_str() == Some("cutaway-http-server.requests.total")
                })
                .and_then(|value| value["value"].as_f64())
        }
    }

    fn test_directory(name: &str) -> std::path::PathBuf {
        let directory = std::env::temp_dir().join(format!(
            "cutaway-{name}-{}",
            crate::IdString::generate().as_str()
        ));
        std::fs::create_dir_all(&directory).unwrap();
        directory
    }
}
