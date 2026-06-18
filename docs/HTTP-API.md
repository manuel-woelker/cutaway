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
  "includeTasks": true,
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
| `includeMetrics` | boolean | No | Includes metric definitions when available. Defaults to `true`. |
| `includeTasks` | boolean | No | Includes task definitions when available. Defaults to `true`. |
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
        "metrics": [
          {
            "id": "api-gateway.latency",
            "componentId": "api-gateway",
            "label": "Latency",
            "description": "Representative request latency.",
            "unit": "ms"
          },
          {
            "id": "api-gateway.requests",
            "componentId": "api-gateway",
            "label": "Traffic",
            "description": "Requests handled per minute.",
            "unit": "rpm"
          }
        ],
        "tasks": [
          {
            "id": "api-gateway.http.request",
            "componentId": "api-gateway",
            "label": "HTTP request",
            "description": "Handles one inbound HTTP request."
          }
        ],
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
        "metrics": [
          {
            "id": "component-catalog.latency",
            "componentId": "component-catalog",
            "label": "Latency",
            "description": "Representative request latency.",
            "unit": "ms"
          }
        ],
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
| `metrics` | object[] | No | Metric definitions. Present when `includeMetrics=true` and definitions are available. |
| `tasks` | object[] | No | Task definitions. Present when `includeTasks=true` and definitions are available. |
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

# How does a client retrieve current metric values?

Send a `getMetricValues` request:

```json
{
  "type": "getMetricValues",
  "componentIds": ["api-gateway"],
  "metricIds": []
}
```

Both filters are optional.
Clients should prefer sending `componentIds` or `metricIds` so the server does not need to return every current value.

The service returns cached current values that were last written through Cutaway's metric update API.
The request does not execute metric collection logic synchronously.
Metric updates are applied by a background worker, so reads are eventually consistent.
Immediately reading metric values after dropping a metrics update guard may return the previous value until the worker has drained the queued update.
The metric update queue is bounded.
If the queue is full, Cutaway drops the queued update batch and reports that through the `cutaway-metrics.events.dropped` metric on the `cutaway-metrics` component.

```json
{
  "error": null,
  "data": {
    "generatedAt": 1781712000000,
    "values": [
      {
        "metricId": "api-gateway.latency",
        "componentId": "api-gateway",
        "value": 18,
        "updatedAt": 1781711999000
      }
    ]
  }
}
```

# What fields does a metric definition have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | Yes | Stable metric identifier. |
| `componentId` | string | Yes | Component that owns this metric. |
| `label` | string | Yes | Human-readable display label. |
| `description` | string | Yes | Short explanation of what is measured. |
| `unit` | string | Yes | Display unit, such as `ms`, `%`, or `rpm`. |

# What fields does a metric value have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `metricId` | string | Yes | Metric definition this value belongs to. |
| `componentId` | string | Yes | Component that owns the metric. |
| `value` | number | Yes | Latest current value. |
| `updatedAt` | number | Yes | Unix epoch milliseconds when Cutaway recorded the value. |

# How does a client retrieve task executions?

Send a `getTaskExecutions` request:

```json
{
  "type": "getTaskExecutions",
  "componentIds": ["api-gateway"],
  "taskIds": [],
  "limit": 10
}
```

All filters are optional.
Clients should prefer sending `componentIds` or `taskIds` so the server does not need to return every retained execution.

```json
{
  "error": null,
  "data": {
    "generatedAt": 1781712000000,
    "executions": [
      {
        "id": "35G7u3M7r6vS8JvP8x6k7bQ9a0b",
        "taskId": "api-gateway.http.request",
        "componentId": "api-gateway",
        "startedAt": 1781711999000,
        "finishedAt": 1781711999042,
        "parameters": {
          "method": "GET",
          "path": "/catalog"
        },
        "events": [
          {
            "timestamp": 1781711999000,
            "eventType": "started"
          },
          {
            "timestamp": 1781711999010,
            "eventType": "message",
            "message": "Routing request to component catalog."
          },
          {
            "timestamp": 1781711999042,
            "eventType": "finished"
          }
        ],
        "outcome": "success",
        "result": {
          "http.status": "200"
        }
      }
    ]
  }
}
```

# What fields does a task definition have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | Yes | Stable task identifier. |
| `componentId` | string | Yes | Component that owns this task. |
| `label` | string | Yes | Human-readable display label. |
| `description` | string | Yes | Short explanation of what the task represents. |

# What fields does a task execution have?

| Field | Type | Required | Description |
| --- | --- | --- | --- |
| `id` | string | Yes | Stable identifier for this execution instance. |
| `taskId` | string | Yes | Task definition this execution belongs to. |
| `componentId` | string | Yes | Component that owns the task. |
| `startedAt` | number | Yes | Unix epoch milliseconds when the execution started. |
| `finishedAt` | number | No | Unix epoch milliseconds when the execution finished. |
| `parameters` | object | No | Non-secret execution parameters. |
| `events` | object[] | No | Timestamped execution events. |
| `outcome` | string | No | `success`, `failure`, or `cancelled`. Omitted for running executions. |
| `result` | object | No | Small non-secret result values, such as `http.status`. |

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
