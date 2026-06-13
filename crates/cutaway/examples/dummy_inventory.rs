use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};

use cutaway::registry::CutawayRegistry;
use cutaway::{Handler, HttpRequest};

const ADDRESS: &str = "127.0.0.1:3000";

fn main() {
    let handler = Handler::with_registry(dummy_registry());
    let listener = TcpListener::bind(ADDRESS).expect("failed to bind HTTP server");

    println!("Serving Cutaway at http://{ADDRESS}/cutaway");
    println!("Try the UI:");
    println!("curl -s http://{ADDRESS}/cutaway");
    println!("Try the inventory API:");
    println!(
        "curl -s http://{ADDRESS}/cutaway -H 'content-type: application/json' -d '{{\"type\":\"getComponentInventory\",\"environment\":\"local\",\"includeMetrics\":true,\"includeConfiguration\":true}}'"
    );

    for stream in listener.incoming() {
        match stream {
            Ok(stream) => handle_connection(stream, &handler),
            Err(error) => eprintln!("failed to accept connection: {error}"),
        }
    }
}

fn handle_connection(stream: TcpStream, handler: &Handler) {
    let request = match read_http_request(stream) {
        Ok(request) => request,
        Err(error) => {
            eprintln!("failed to read request: {error}");
            return;
        }
    };

    let response = if request.path == "/cutaway" {
        handler.handle(HttpRequest {
            method: &request.method,
            body: &request.body,
        })
    } else {
        handler.handle(HttpRequest {
            method: "POST",
            body: r#"{"type":"unsupported"}"#,
        })
    };

    if let Err(error) = write_http_response(request.stream, response.headers, &response.body) {
        eprintln!("failed to write response: {error}");
    }
}

struct RawHttpRequest {
    method: String,
    path: String,
    body: String,
    stream: TcpStream,
}

fn read_http_request(stream: TcpStream) -> std::io::Result<RawHttpRequest> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    let mut request_parts = request_line.split_whitespace();
    let method = request_parts.next().unwrap_or_default().to_string();
    let path = request_parts.next().unwrap_or_default().to_string();

    let mut content_length = 0usize;

    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;

        if header == "\r\n" || header.is_empty() {
            break;
        }

        if let Some((name, value)) = header.split_once(':')
            && name.eq_ignore_ascii_case("content-length")
        {
            content_length = value.trim().parse().unwrap_or(0);
        }
    }

    let mut body_bytes = vec![0; content_length];
    reader.read_exact(&mut body_bytes)?;

    Ok(RawHttpRequest {
        method,
        path,
        body: String::from_utf8_lossy(&body_bytes).into_owned(),
        stream,
    })
}

fn write_http_response(
    mut stream: TcpStream,
    headers: Vec<(String, String)>,
    body: &str,
) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n",
        body.len()
    )?;

    for (name, value) in headers {
        write!(stream, "{name}: {value}\r\n")?;
    }

    write!(stream, "\r\n{body}")
}

fn dummy_registry() -> CutawayRegistry {
    let registry = CutawayRegistry::default();

    register_component(
        &registry,
        DummyComponent {
            id: "api-gateway",
            name: "API Gateway",
            status: "healthy",
            description: "Terminates external traffic and routes requests into the system.",
            tags: &["edge", "http"],
            level: 0,
            latency_ms: 18,
            requests_per_minute: 1850,
            error_rate: 0.03,
            runtime: "container",
            region: "eu-central-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "identity-service",
            name: "Identity Service",
            status: "healthy",
            description: "Validates user sessions and service-to-service credentials.",
            tags: &["security", "oauth"],
            level: 1,
            latency_ms: 24,
            requests_per_minute: 920,
            error_rate: 0.08,
            runtime: "container",
            region: "eu-central-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "component-catalog",
            name: "Component Catalog",
            status: "busy",
            description: "Stores discovered components and their dependency relationships.",
            tags: &["core", "graph"],
            level: 1,
            latency_ms: 41,
            requests_per_minute: 1320,
            error_rate: 0.14,
            runtime: "container",
            region: "eu-central-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "inspector-worker",
            name: "Inspector Worker",
            status: "busy",
            description: "Collects runtime snapshots from configured systems.",
            tags: &["worker", "runtime"],
            level: 2,
            latency_ms: 72,
            requests_per_minute: 430,
            error_rate: 0.22,
            runtime: "container",
            region: "eu-west-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "event-stream",
            name: "Event Stream",
            status: "healthy",
            description: "Buffers topology changes and metric updates for downstream views.",
            tags: &["queue", "events"],
            level: 3,
            latency_ms: 9,
            requests_per_minute: 2100,
            error_rate: 0.01,
            runtime: "managed",
            region: "eu-central-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "runtime-store",
            name: "Runtime Store",
            status: "degraded",
            description: "Persists component state, metric samples, and inspection history.",
            tags: &["database", "storage"],
            level: 4,
            latency_ms: 116,
            requests_per_minute: 760,
            error_rate: 1.4,
            runtime: "managed",
            region: "eu-central-1",
        },
    );
    register_component(
        &registry,
        DummyComponent {
            id: "notification-service",
            name: "Notification Service",
            status: "unknown",
            description: "Sends alerts when topology or health signals change.",
            tags: &["alerts", "email"],
            level: 4,
            latency_ms: 33,
            requests_per_minute: 180,
            error_rate: 0.0,
            runtime: "serverless",
            region: "eu-west-1",
        },
    );

    register_dependency(
        &registry,
        "api-gateway",
        "identity-service",
        "authenticates",
    );
    register_dependency(&registry, "api-gateway", "component-catalog", "queries");
    register_dependency(
        &registry,
        "component-catalog",
        "inspector-worker",
        "dispatches",
    );
    register_dependency(&registry, "inspector-worker", "event-stream", "publishes");
    register_dependency(
        &registry,
        "inspector-worker",
        "runtime-store",
        "writes snapshots",
    );
    register_dependency(&registry, "event-stream", "runtime-store", "persists");
    register_dependency(
        &registry,
        "identity-service",
        "runtime-store",
        "reads policy",
    );
    register_dependency(
        &registry,
        "event-stream",
        "notification-service",
        "notifies",
    );

    registry
}

struct DummyComponent {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    level: u32,
    latency_ms: u32,
    requests_per_minute: u32,
    error_rate: f32,
    runtime: &'static str,
    region: &'static str,
}

fn register_component(registry: &CutawayRegistry, dummy: DummyComponent) {
    registry.register_component(|component| {
        component.set_id(dummy.id);
        component.set_name(dummy.name);
        component.set_status(dummy.status);
        component.set_description(dummy.description);
        for tag in dummy.tags {
            component.add_tag(*tag);
        }
        component.set_level(dummy.level);
        component.set_metrics(
            dummy.latency_ms,
            dummy.requests_per_minute,
            dummy.error_rate,
        );
        component.set_configuration("runtime", dummy.runtime);
        component.set_configuration("region", dummy.region);
    });
}

fn register_dependency(registry: &CutawayRegistry, from: &str, to: &str, label: &str) {
    registry.register_dependency(|dependency| {
        dependency.set_from(from);
        dependency.set_to(to);
        dependency.set_label(label);
    });
}
