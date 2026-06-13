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

    registry.register_component(|component| {
        component.set_id("api-gateway");
        component.set_name("API Gateway");
        component.set_status("healthy");
        component
            .set_description("Terminates external traffic and routes requests into the system.");
        component.add_tag("edge");
        component.add_tag("http");
        component.set_metrics(18, 1850, 0.03);
        component.set_configuration("runtime", "container");
        component.set_configuration("region", "eu-central-1");
    });

    registry.register_component(|component| {
        component.set_id("component-catalog");
        component.set_name("Component Catalog");
        component.set_status("busy");
        component
            .set_description("Stores discovered components and their dependency relationships.");
        component.add_tag("core");
        component.set_metrics(41, 1320, 0.14);
        component.set_configuration("runtime", "container");
        component.set_configuration("region", "eu-central-1");
    });

    registry.register_dependency(|dependency| {
        dependency.set_from("api-gateway");
        dependency.set_to("component-catalog");
        dependency.set_label("queries");
    });

    registry
}
