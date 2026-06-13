use crate::api_error::ApiError;
use crate::api_request::ApiRequest;
use crate::api_response::ApiResponse;
use crate::get_component_inventory_request::GetComponentInventoryRequest;
use crate::http_request::HttpRequest;
use crate::http_result::HttpResult;
use crate::registry::CutawayRegistry;

const INDEX_HTML: &str = include_str!("../resources/index.html");

/// Handles Cutaway HTTP requests.
#[derive(Clone, Default)]
pub struct Handler {
    registry: CutawayRegistry,
}

impl Handler {
    /// Creates a handler.
    pub fn new() -> Self {
        Self::with_registry(CutawayRegistry::default())
    }

    /// Creates a handler backed by a registry.
    pub fn with_registry(registry: CutawayRegistry) -> Self {
        Self { registry }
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
        let inventory = self.registry.component_inventory(
            request.environment.unwrap_or_else(|| "local".to_string()),
            request.include_metrics,
            request.include_configuration,
        );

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

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::registry::CutawayRegistry;
    use crate::{Handler, HttpRequest};

    #[test]
    fn returns_component_inventory() {
        let handler = Handler::with_registry(sample_registry());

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
        let handler = Handler::with_registry(sample_registry());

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
        let handler = Handler::with_registry(sample_registry());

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

    fn sample_registry() -> CutawayRegistry {
        let registry = CutawayRegistry::default();

        registry.register_component(|component| {
            component.set_id("api-gateway");
            component.set_name("API Gateway");
            component.set_status("healthy");
            component.set_description(
                "Terminates external traffic and routes requests into the system.",
            );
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
            component.set_description(
                "Stores discovered components and their dependency relationships.",
            );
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
}
