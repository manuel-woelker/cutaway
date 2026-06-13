# What is this API for?

The Cutaway HTTP API exposes component inventory data collected from a target system.
The first supported use case is retrieving a graph-ready list of components and dependencies for the UI.

The API uses one JSON endpoint with request types instead of route-per-resource HTTP semantics.
This keeps the transport simple while the product shape is still early.

# What is the endpoint?

Use:

```http
POST /cutaway
Content-Type: application/json
```

Every request is sent as JSON.
The request body must include a `type` field that determines what operation the service should perform.

# How does a client retrieve the component inventory?

Send a `getComponentInventory` request:

```json
{
  "type": "getComponentInventory",
  "environment": "staging",
  "includeMetrics": true,
  "includeConfiguration": false
}
```

The service returns the current component inventory snapshot known by the service.
The response includes components, dependency edges, and metadata describing when and how the snapshot was produced.

# What request fields are supported?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `type` | string | Yes | Request discriminator. Use `getComponentInventory` for this operation. |
| `environment` | string | No | Filters the inventory to one environment, such as `local`, `staging`, or `production`. |
| `includeMetrics` | boolean | No | Includes lightweight runtime metrics when available. Defaults to `true`. |
| `includeConfiguration` | boolean | No | Includes non-secret configuration summaries when available. Defaults to `false`. |

# How are successful responses represented?

The service always returns HTTP `200 OK`.
Successful responses have `error: null` and a `data` object.

```json
{
  "error": null,
  "data": {
    "inventoryId": "inv_01jz8d7w0vzpj6vmqx4w2pmk8a",
    "generatedAt": "2026-06-11T10:45:00Z",
    "environment": "staging",
    "components": [
      {
        "id": "api-gateway",
        "name": "API Gateway",
        "status": "healthy",
        "description": "Terminates external traffic and routes requests into the system.",
        "tags": ["edge", "http"],
        "layoutHints": {
          "level": 0
        },
        "metrics": {
          "latencyMs": 18,
          "requestsPerMinute": 1850,
          "errorRate": 0.03
        },
        "configuration": {
          "runtime": "container",
          "region": "eu-central-1"
        }
      },
      {
        "id": "component-catalog",
        "name": "Component Catalog",
        "status": "busy",
        "description": "Stores discovered components and their dependency relationships.",
        "tags": ["core"],
        "metrics": {
          "latencyMs": 41,
          "requestsPerMinute": 1320,
          "errorRate": 0.14
        },
        "configuration": {
          "runtime": "container",
          "region": "eu-central-1"
        }
      }
    ],
    "dependencies": [
      {
        "from": "api-gateway",
        "to": "component-catalog",
        "label": "queries"
      }
    ]
  }
}
```

# What fields does a component have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | Yes | Stable component identifier within the inventory. |
| `name` | string | Yes | Human-readable component name. |
| `status` | string | Yes | Current known health state. Initial values: `healthy`, `degraded`, `busy`, `unknown`. |
| `description` | string | No | Short human-readable summary. |
| `tags` | string[] | No | Labels for filtering and grouping. |
| `layoutHints` | object | No | Optional graph layout guidance. |
| `metrics` | object | No | Lightweight runtime metrics. Present when `includeMetrics=true` and data is available. |
| `configuration` | object | No | Non-secret configuration summary. Present when `includeConfiguration=true` and data is available. |

# What layout hints can a component have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `level` | number | No | Preferred hierarchy level or graph column for the component. Lower values should appear earlier in the dependency hierarchy. |

# What fields does a dependency have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `from` | string | Yes | Source component `id`. |
| `to` | string | Yes | Target component `id`. |
| `label` | string | No | Short display label for graph edges. |

Both `from` and `to` must reference component IDs present in the same response.

# How are errors represented?

The service always returns HTTP `200 OK`, including for application errors.
Errors are distinguished by the `error` field in the JSON response.

Error responses have `data: null`:

```json
{
  "error": {
    "code": "invalid_request",
    "message": "includeMetrics must be true or false"
  },
  "data": null
}
```

Initial error codes:

| Code | When |
| --- | --- |
| `invalid_request` | The request body is malformed, has an unsupported `type`, or includes invalid fields. |
| `environment_not_found` | The requested environment is unknown. |
| `internal_error` | The service failed unexpectedly. |
| `inventory_unavailable` | No inventory snapshot is currently available. |

# What should clients assume about freshness?

`generatedAt` describes when the inventory snapshot was produced.
Clients should treat the response as a snapshot, not a streaming view.

The first implementation can return generated sample data.
Once runtime collection exists, the service should update the `getComponentInventory` response without changing the response shape unless a versioned API change is required.

# What should not be exposed?

The API must not expose secrets, raw environment variables, tokens, credentials, or full configuration files.
Configuration values should be summarized, redacted, or omitted unless they are safe to show in a developer-facing UI.

# What should be versioned?

Breaking response changes should use a new request `type` or an explicit version field in the request body.
Additive fields may be introduced when older clients can safely ignore them.
