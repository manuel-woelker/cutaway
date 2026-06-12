use std::collections::BTreeMap;

use crate::api_error::ApiError;
use crate::api_request::ApiRequest;
use crate::api_response::ApiResponse;
use crate::component::Component;
use crate::component_dependency::ComponentDependency;
use crate::component_inventory::ComponentInventory;
use crate::component_metrics::ComponentMetrics;
use crate::get_component_inventory_request::GetComponentInventoryRequest;
use crate::http_request::HttpRequest;
use crate::http_result::HttpResult;

const INDEX_HTML: &str = include_str!("../resources/index.html");

/// Handles Cutaway HTTP requests.
#[derive(Debug, Default, Clone, Copy)]
pub struct Handler;

impl Handler {
    /// Creates a handler.
    pub fn new() -> Self {
        Self
    }

    /// Handles a request and returns a JSON response body.
    pub fn handle(&self, request: HttpRequest<'_>) -> HttpResult {
        if request.method.eq_ignore_ascii_case("GET") {
            return HttpResult::html(INDEX_HTML);
        }

        if !request.method.eq_ignore_ascii_case("POST") {
            return self.serialize_error(ApiError::invalid_request(format!(
                "unsupported method: {}",
                request.method
            )));
        }

        let api_request = match serde_json::from_str::<ApiRequest>(request.body) {
            Ok(api_request) => api_request,
            Err(error) => {
                return self.serialize_error(ApiError::invalid_request(format!(
                    "invalid request body: {error}"
                )));
            }
        };

        match api_request {
            ApiRequest::GetComponentInventory(request) => {
                self.handle_get_component_inventory(request)
            }
        }
    }

    fn handle_get_component_inventory(&self, request: GetComponentInventoryRequest) -> HttpResult {
        let inventory = sample_component_inventory(request);
        self.serialize_response(ApiResponse::success(inventory))
    }

    fn serialize_error(&self, error: ApiError) -> HttpResult {
        self.serialize_response(ApiResponse::error(error))
    }

    fn serialize_response<T>(&self, response: ApiResponse<T>) -> HttpResult
    where
        T: serde::Serialize,
    {
        match serde_json::to_string(&response) {
            Ok(body) => HttpResult::json(body),
            Err(error) => fallback_internal_error_body(error),
        }
    }
}

fn fallback_internal_error_body(error: serde_json::Error) -> HttpResult {
    let error_response = ApiResponse::error(ApiError::internal_error(format!(
        "failed to serialize response: {error}"
    )));

    HttpResult::json(
        serde_json::to_string(&error_response).unwrap_or_else(|_| {
            "{\"error\":{\"code\":\"internal_error\",\"message\":\"failed to serialize response\"},\"data\":null}"
                .to_string()
        }),
    )
}

fn sample_component_inventory(request: GetComponentInventoryRequest) -> ComponentInventory {
    let environment = request.environment.unwrap_or_else(|| "local".to_string());
    let include_metrics = request.include_metrics;
    let include_configuration = request.include_configuration;

    ComponentInventory {
        inventory_id: "inv_sample_01".to_string(),
        generated_at: "2026-06-11T10:45:00Z".to_string(),
        environment,
        components: vec![
            sample_component(
                SampleComponent {
                    id: "api-gateway",
                    name: "API Gateway",
                    status: "healthy",
                    description: "Terminates external traffic and routes requests into the system.",
                    tags: vec!["edge", "http"],
                    metrics: ComponentMetrics {
                        latency_ms: 18,
                        requests_per_minute: 1850,
                        error_rate: 0.03,
                    },
                },
                include_metrics,
                include_configuration,
            ),
            sample_component(
                SampleComponent {
                    id: "component-catalog",
                    name: "Component Catalog",
                    status: "busy",
                    description: "Stores discovered components and their dependency relationships.",
                    tags: vec!["core"],
                    metrics: ComponentMetrics {
                        latency_ms: 41,
                        requests_per_minute: 1320,
                        error_rate: 0.14,
                    },
                },
                include_metrics,
                include_configuration,
            ),
        ],
        dependencies: vec![ComponentDependency {
            from: "api-gateway".to_string(),
            to: "component-catalog".to_string(),
            label: Some("queries".to_string()),
        }],
    }
}

struct SampleComponent {
    id: &'static str,
    name: &'static str,
    status: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    metrics: ComponentMetrics,
}

fn sample_component(
    sample: SampleComponent,
    include_metrics: bool,
    include_configuration: bool,
) -> Component {
    Component {
        id: sample.id.to_string(),
        name: sample.name.to_string(),
        status: sample.status.to_string(),
        description: Some(sample.description.to_string()),
        tags: sample.tags.into_iter().map(str::to_string).collect(),
        metrics: include_metrics.then_some(sample.metrics),
        configuration: include_configuration.then(sample_configuration),
    }
}

fn sample_configuration() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("runtime".to_string(), "container".to_string()),
        ("region".to_string(), "eu-central-1".to_string()),
    ])
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::{Handler, HttpRequest};

    #[test]
    fn returns_component_inventory() {
        let handler = Handler::new();

        let result = handler.handle(HttpRequest {
            method: "POST",
            body: r#"{"type":"getComponentInventory","environment":"staging"}"#,
        });

        let body: serde_json::Value = serde_json::from_str(&result.body).unwrap();

        assert_eq!(body["error"], serde_json::Value::Null);
        assert_eq!(body["data"]["environment"], "staging");
        assert_eq!(body["data"]["components"][0]["id"], "api-gateway");
        assert_eq!(
            body["data"]["dependencies"][0],
            json!({
                "from": "api-gateway",
                "to": "component-catalog",
                "label": "queries"
            })
        );
    }

    #[test]
    fn omits_metrics_and_configuration_when_not_requested() {
        let handler = Handler::new();

        let result = handler.handle(HttpRequest {
            method: "POST",
            body: r#"{"type":"getComponentInventory","includeMetrics":false}"#,
        });

        let body: serde_json::Value = serde_json::from_str(&result.body).unwrap();
        let component = &body["data"]["components"][0];

        assert!(component.get("metrics").is_none());
        assert!(component.get("configuration").is_none());
    }

    #[test]
    fn includes_configuration_when_requested() {
        let handler = Handler::new();

        let result = handler.handle(HttpRequest {
            method: "POST",
            body: r#"{"type":"getComponentInventory","includeConfiguration":true}"#,
        });

        let body: serde_json::Value = serde_json::from_str(&result.body).unwrap();

        assert_eq!(
            body["data"]["components"][0]["configuration"],
            json!({
                "region": "eu-central-1",
                "runtime": "container"
            })
        );
    }

    #[test]
    fn returns_error_response_for_invalid_json() {
        let handler = Handler::new();

        let result = handler.handle(HttpRequest {
            method: "POST",
            body: "not json",
        });

        let body: serde_json::Value = serde_json::from_str(&result.body).unwrap();

        assert_eq!(body["data"], serde_json::Value::Null);
        assert_eq!(body["error"]["code"], "invalid_request");
    }

    #[test]
    fn returns_embedded_ui_for_get_requests() {
        let handler = Handler::new();

        let result = handler.handle(HttpRequest {
            method: "GET",
            body: "",
        });

        assert!(result.body.contains("<!doctype html>"));
        assert!(result.body.contains("<div id=\"root\"></div>"));
        assert_eq!(
            result.headers,
            vec![(
                "content-type".to_string(),
                "text/html; charset=utf-8".to_string()
            )]
        );
    }
}
