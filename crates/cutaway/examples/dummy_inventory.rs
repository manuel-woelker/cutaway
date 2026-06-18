const PORT: u16 = 3000;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

fn main() {
    let cutaway = cutaway::init()
        .register_self()
        .with_http_server(PORT)
        .start()
        .expect("failed to start Cutaway");

    register_dummy_inventory(&cutaway);

    let address = cutaway
        .http_server_address()
        .expect("Cutaway HTTP server should be enabled");

    println!("Serving Cutaway at http://{address}/cutaway");
    println!("Try the UI:");
    println!("curl -s http://{address}/cutaway");
    println!("Try the inventory API:");
    println!(
        "curl -s http://{address}/cutaway -H 'content-type: application/json' -d '{{\"type\":\"getComponentInventory\",\"environment\":\"local\",\"includeMetrics\":true,\"includeConfiguration\":true}}'"
    );

    cutaway
        .wait_for_http_server()
        .expect("Cutaway HTTP server failed");
}

fn register_dummy_inventory(cutaway: &cutaway::Cutaway) {
    let metrics = vec![
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
        register_component(
            cutaway,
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
        ),
    ];

    register_dependency(cutaway, "api-gateway", "identity-service", "authenticates");
    register_dependency(cutaway, "api-gateway", "component-catalog", "queries");
    register_dependency(
        cutaway,
        "component-catalog",
        "inspector-worker",
        "dispatches",
    );
    register_dependency(cutaway, "inspector-worker", "event-stream", "publishes");
    register_dependency(
        cutaway,
        "inspector-worker",
        "runtime-store",
        "writes snapshots",
    );
    register_dependency(cutaway, "event-stream", "runtime-store", "persists");
    register_dependency(cutaway, "identity-service", "runtime-store", "reads policy");
    register_dependency(cutaway, "event-stream", "notification-service", "notifies");

    update_dummy_metrics(cutaway.registry(), &metrics, 0);

    let registry = cutaway.registry();
    let metrics = Arc::new(metrics);
    let tick = Arc::new(AtomicU64::new(1));

    cutaway.every(Duration::from_secs(2), move || {
        let tick = tick.fetch_add(1, Ordering::Relaxed);
        update_dummy_metrics(registry.clone(), &metrics, tick);
    });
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

struct DummyMetricHandles {
    latency: cutaway::MetricHandle,
    requests: cutaway::MetricHandle,
    error_rate: cutaway::MetricHandle,
    inspect_task: cutaway::TaskHandle,
    base_latency_ms: u32,
    base_requests_per_minute: u32,
    base_error_rate: f32,
}

fn register_component(cutaway: &cutaway::Cutaway, dummy: DummyComponent) -> DummyMetricHandles {
    cutaway.register_component(|component| {
        component.set_id(dummy.id);
        component.set_name(dummy.name);
        component.set_status(dummy.status);
        component.set_description(dummy.description);
        for tag in dummy.tags {
            component.add_tag(*tag);
        }
        component.set_level(dummy.level);
        let latency = component.register_metric(|metric| {
            metric.set_id(format!("{}.latency", dummy.id));
            metric.set_label("Latency");
            metric.set_description("Representative request latency.");
            metric.set_unit("ms");
        });
        let requests = component.register_metric(|metric| {
            metric.set_id(format!("{}.requests", dummy.id));
            metric.set_label("Traffic");
            metric.set_description("Requests handled per minute.");
            metric.set_unit("rpm");
        });
        let error_rate = component.register_metric(|metric| {
            metric.set_id(format!("{}.error-rate", dummy.id));
            metric.set_label("Error rate");
            metric.set_description("Percentage of requests that failed.");
            metric.set_unit("%");
        });
        let inspect_task = component.register_task(|task| {
            task.set_id(format!("{}.inspect", dummy.id));
            task.set_label("Inspect component");
            task.set_description("Collects a fresh runtime snapshot for this component.");
        });
        component.set_configuration("runtime", dummy.runtime);
        component.set_configuration("region", dummy.region);

        DummyMetricHandles {
            latency,
            requests,
            error_rate,
            inspect_task,
            base_latency_ms: dummy.latency_ms,
            base_requests_per_minute: dummy.requests_per_minute,
            base_error_rate: dummy.error_rate,
        }
    })
}

fn update_dummy_metrics(
    registry: cutaway::registry::CutawayRegistry,
    components: &[DummyMetricHandles],
    tick: u64,
) {
    let mut metrics = registry.update_metrics();

    for (index, component) in components.iter().enumerate() {
        let drift = ((tick + index as u64) % 7) as f64;

        metrics.set(&component.latency, component.base_latency_ms as f64 + drift);
        metrics.set(
            &component.requests,
            component.base_requests_per_minute as f64 + drift * 23.0,
        );
        metrics.set(
            &component.error_rate,
            component.base_error_rate as f64 + drift * 0.01,
        );

        if tick == 0 && index < 3 {
            let mut execution = component.inspect_task.begin_execution();
            execution.set_parameter("source", "dummy");
            execution.message("Collected example runtime data.");
            execution.set_result("components", "1");
            execution.finish_success();
        }
    }
}

fn register_dependency(
    cutaway: &cutaway::Cutaway,
    from: &'static str,
    to: &'static str,
    label: &str,
) {
    cutaway.register_dependency(|dependency| {
        dependency.set_from(from);
        dependency.set_to(to);
        dependency.set_label(label);
    });
}
