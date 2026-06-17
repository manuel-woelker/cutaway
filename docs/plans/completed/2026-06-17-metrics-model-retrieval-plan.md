# What problem are we solving?

Cutaway currently exposes a small fixed `ComponentMetrics` object on each component.
That is useful for the demo, but it does not model metrics as first-class runtime observations.

Metrics should have stable metadata:

- an ID
- a label
- a description
- a unit

The value of a metric changes over time, so the design should avoid treating current metric values as static component inventory.
The retrieval path should be efficient, ergonomic for embedders, and friendly to adapters for existing metrics libraries.
Current metric values should be polled on demand rather than continuously fetched by default.

# What should the metrics model represent?

Add explicit metric definitions and metric samples.

A metric definition should describe what can be measured:

- `MetricId`
- `label`
- `description`
- `unit`
- owning or related `ComponentId`
- optional tags or attributes if needed later

A metric value should describe what was measured now:

- `MetricId`
- numeric value
- `updatedAt`, recording when this metric value was last written
- optional snapshot generation time for the response as a whole
- optional attributes if the metric library supports dimensions

Keep the first version intentionally simple.
Prefer scalar numeric values before adding histograms, percentiles, counters, gauges, or time-series query semantics.

# How should metric values be retrieved?

Metric metadata and metric values should be retrieved through different paths.
Inventory retrieval should describe the available metrics.
Current-value retrieval should read the latest values that were written through metric handles.

On-demand polling is the right default because it:

- avoids work for metrics that are not visible in the UI
- prevents graph inventory refreshes from becoming high-frequency metrics scrapes
- gives adapters control over expensive update paths
- keeps the default server behavior simple and predictable
- leaves room for later opt-in auto-refresh without changing the core API

The UI should initially poll values when a component details view needs them.
It can add a manual refresh control or a small opt-in refresh interval later, but passive background polling should not be required for the first version.

# What retrieval implementation options should we consider?

There are three practical options for current metric values.

Option 1: read values from the registry under one read lock.

This is simplest, but it makes the registry hold fast-changing data.
It also encourages taking the registry lock whenever metric values are scraped.
That is acceptable for demos, but it will age poorly for busy systems.

Option 2: store each metric as an individually synchronized value.

This lets each metric update independently, but retrieving a full snapshot may take one lock or atomic read per metric.
That is fine for a handful of metrics, but it can become noisy and slow with larger inventories.
It also leaks synchronization choices into the registration API.

Option 3: registered metrics return opaque handles and values are updated in batches.

This should be the preferred design.
The registry stores stable metric definitions, and each registered metric returns an opaque `MetricHandle`.
Internally, the handle can be a small index into a metric value vector plus a store identity used for validation.
Application code updates values through a short-lived update guard that can update many handles while Cutaway holds the metric store lock once.
The HTTP API reads the latest cached values on demand.
Each update should store both the value and the update timestamp in Cutaway's internal metric value store.

Recommended first implementation:

- the registry owns metric definitions
- a separate metric value store owns the current values
- registering a metric appends a slot to the value store and returns a `MetricHandle`
- the inventory API can include metric definitions
- a separate current-values API retrieves cached values on demand
- value reads and writes should avoid taking one lock per metric
- adapters can update handles from their own collection loops without changing Cutaway's core registry model

Option 4: register collectors that compute values during request handling.

This remains useful for some adapters, but it should not be the default.
Running collectors during HTTP requests can make user-facing latency depend on arbitrary instrumentation code.
Prefer periodic or application-driven batched updates, then let HTTP requests read the latest cached values.

# What should the public Rust API feel like?

The component builder should support declaring metrics close to the component registration code.
The API should stay ergonomic for hand-written integrations:

```rust
component.register_metric(|metric| {
    metric.set_id("http.requests");
    metric.set_label("HTTP requests");
    metric.set_description("Requests handled by the API gateway.");
    metric.set_unit("requests/s");
})
```

Registering a metric should return a handle that can be cloned and passed into update batches:

```rust
let request_rate = component.register_metric(|metric| {
    metric.set_id("http.requests");
    metric.set_label("HTTP requests");
    metric.set_description("Requests handled by the API gateway.");
    metric.set_unit("requests/s");
});

let mut metrics = cutaway.update_metrics();
metrics.set(&request_rate, 42.0);
```

Internally, `update_metrics` should acquire the metric value store lock once and return a short-lived update guard.
The guard releases the lock when it is dropped.
The guard can write several metric values:

```rust
let mut metrics = cutaway.update_metrics();
metrics.set(&request_rate, 42.0);
metrics.set(&p95_latency, 128.0);
metrics.clear(&error_rate);
```

`set` should record `updatedAt` using Cutaway's clock.
`clear` should remove the current value or mark it unavailable without removing the metric definition.

The exact names can change during implementation, but the important boundary is that metric metadata and metric values are registered separately.
Metric registration should allocate a value slot and return an opaque handle.
Updating metrics through one batch should be cheap enough to use in normal application code.
Avoid putting mutating methods directly on `MetricHandle` in the first implementation; it makes the locking behavior less obvious and encourages one lock per metric update.
Also avoid doing expensive work while holding the update guard.
Compute values first, acquire the guard, write the values, and let the guard drop quickly.

# How should periodic metric updates work?

Cutaway should provide a convenience API for periodic update tasks, but it should not require users to use it.
Some applications will call `update_metrics` directly from request paths, background workers, or existing telemetry callbacks.

The convenience API should let users register a task with a library-defined interval:

```rust
cutaway.every(Duration::from_secs(5), move || {
    let current_rate = read_request_rate();
    let current_latency = read_p95_latency();

    let mut metrics = cutaway.update_metrics();
    metrics.set(&request_rate, current_rate);
    metrics.set(&p95_latency, current_latency);
});
```

The interval should be defined by the Cutaway library API rather than hidden in the HTTP/UI layer.
The task should run in the process that owns the `Cutaway` instance.
For the first implementation, keep this simple:

- support fixed intervals
- start tasks when the Cutaway instance starts
- stop tasks when the Cutaway instance is dropped or the server shuts down
- prevent task panics from killing the HTTP server thread
- document that tasks should be quick and non-blocking
- encourage each task to call `update_metrics` once per tick after collecting values

This makes the HTTP metric endpoint cheap.
It reads the latest known values instead of running arbitrary metric collection code in the request path.

# How should adapters for metrics libraries work?

Expose handles, update guards, and periodic update tasks rather than baking in one metrics ecosystem:

- an adapter registers metric definitions and stores the returned handles
- an adapter updates handles through a short-lived update guard from its own telemetry callbacks or polling loop
- an adapter can use Cutaway's periodic task helper when it needs a simple polling loop
- unavailable values can remain unset without failing the full response
- adapter crates or application code can bridge from `metrics`, `opentelemetry`, Prometheus exporters, or custom in-process counters

The core crate should avoid depending on a large metrics library in the first pass.
Adapters can live in optional features or separate crates once the core shape is stable.

# What HTTP API shape should be planned?

Keep the existing single `/cutaway` JSON endpoint and `type` discriminator.

Add a request for metric metadata and a request for current values.
Two reasonable API shapes are:

- extend `getComponentInventory` with `includeMetricDefinitions`
- add a separate `getMetricValues` request for on-demand current values

Recommended first shape:

- keep component inventory mostly structural
- include metric definitions in inventory when requested
- add `getMetricValues` for on-demand current values

This keeps value polling from repeatedly transferring the full component graph.
It also lets the UI refresh metric values for the selected component without re-layouting the component graph.
The server-side `getMetricValues` handler should read cached metric values.
It should not run periodic tasks or call expensive collectors synchronously.

The first `getMetricValues` request should support filters so clients do not need to scrape everything:

- optional `componentIds`
- optional `metricIds`

If both filters are omitted, the API may return all current metric values.
The UI should prefer filtered requests.

# What implementation order should we follow?

- [x] Replace the fixed `ComponentMetrics` demo type with first-class metric definition types.
- [x] Add `MetricId`, likely backed by `IdString`, matching the existing `ComponentId` pattern.
- [x] Add serializable `MetricDefinition`, `MetricSample`, and `MetricSnapshot` structs.
- [x] Add an opaque `MetricHandle` returned when registering a metric.
- [x] Store metric definitions separately from current values.
- [x] Store current metric values and `updatedAt` timestamps in an indexed metric value store.
- [x] Add builder methods for registering metric definitions on components and returning handles.
- [x] Add `Cutaway::update_metrics` returning an RAII update guard that releases the value-store lock on drop.
- [x] Add update-guard methods such as `set(handle, value)` and `clear(handle)`.
- [x] Add a small clock abstraction or injectable time source if needed to keep timestamp tests deterministic.
- [x] Add convenience methods for registering fixed-interval update tasks.
- [x] Ensure periodic tasks update handles, not registry-owned component definitions.
- [x] Add API request/response structs for retrieving current metric values on demand.
- [x] Support filtering metric-value requests by component ID and metric ID.
- [x] Update `docs/HTTP-API.md` with metric metadata and current-value retrieval examples.
- [x] Update the dummy example with several metrics whose handles are periodically updated.
- [x] Update the UI types and API client to understand metric definitions and current values.
- [x] Add UI rendering for metric values in component details without forcing graph layout changes.
- [x] Fetch metric values only when the selected component details view needs them.
- [x] Add a manual refresh affordance before adding any automatic refresh interval.
- [x] Add unit tests for metric ID serialization, registry metric registration, batched metric updates, periodic tasks, and handler responses.
- [x] Add UI tests for parsing and displaying metric definitions and values.
- [x] Run `cargo fmt --all --check`.
- [x] Run `cargo test --workspace --all-targets --all-features`.
- [x] Run `cd ui && pnpm run test`.
- [x] Run `nao check`.

# What was implemented?

Cutaway now models metrics as first-class component metadata and separates current values from inventory structure.
Registering a component metric returns an opaque `MetricHandle`.
Metric values are updated through `Cutaway::update_metrics` or `CutawayRegistry::update_metrics`, which return an RAII guard that holds the metric value-store write lock until dropped.

The value store keeps the latest numeric value and an internally generated `updatedAt` Unix epoch millisecond timestamp.
The current implementation uses one lock around the value vector for clear, cheap batched updates and one read lock for snapshots.

The HTTP API now supports `getMetricValues` with optional `componentIds` and `metricIds` filters.
The UI loads metric values on demand for the selected component details panel and exposes a manual refresh button.
The graph layout continues to use metric definitions only as component metadata and does not re-layout on value refresh.

# What changed from the original plan?

`MetricUnit` was not added as a dedicated Rust type.
Metric units are stored as strings in `MetricDefinition`.
This matches the documented assumption that typed units can wait until UI formatting and adapter needs become more concrete.

The periodic update helper starts tasks immediately and catches panics so later ticks can continue.
Tasks are stopped when the `Cutaway` runtime is dropped.

# What verification was run?

The implementation was verified with:

```bash
cargo fmt --all --check
cargo test --workspace --all-targets --all-features
cd ui && pnpm run check
cd ui && pnpm run test
cd ui && pnpm run build
cd ui && pnpm run build:single
nao check
```

# How should locking be handled?

The registry lock should protect stable registration state:

- components
- dependencies
- metric definitions
- periodic task definitions before startup

Current metric values should live outside the registry inner lock in a metric value store.
The store can be shared by the `Cutaway` update API and by the HTTP handler.
The first implementation should choose a representation that supports efficient snapshot reads without taking one registry lock per metric.

Each value slot should contain:

- the latest numeric value, if any
- the latest `updatedAt`, if any
- optionally a monotonically increasing version for future changed-since support

Possible value-store implementations:

- one `RwLock<Vec<MetricValueSlot>>`, taking a single read lock to snapshot many values
- per-slot atomics for simple `f64` values encoded as `u64`, plus a timestamp strategy
- copy-on-write snapshots for larger metric sets if read contention becomes visible

Start with one lock around the value vector unless tests or usage show it is too coarse.
`update_metrics` should take that write lock once and return an update guard that releases the lock on drop.
Snapshot reads should take one read lock and copy out the requested values.
That keeps the implementation readable while still avoiding one lock per metric value.

Avoid one registry lock per metric value.
Also avoid running arbitrary user update code while serving HTTP requests.
Avoid exposing lock ownership through `MetricHandle`; handles should stay opaque identifiers.
Make the update guard `#[must_use]` if practical, and document that it should not be held across blocking I/O or expensive computation.

# What should be tested?

Core tests should cover:

- `MetricId` behaves like a stable string newtype and can be generated
- metric definitions serialize in camelCase
- definitions are included with the right component IDs
- metric registration returns distinct handles
- cloned handles identify the same metric slot
- the update guard can update several handles while acquiring the value-store lock once
- dropping the update guard releases the lock and allows readers to snapshot values
- batched updates are visible through the metric-values API
- batched updates include an `updatedAt` timestamp
- clearing or unset values are represented consistently
- periodic tasks update handles on the configured interval
- periodic task panics are contained or reported predictably
- inventory-only requests do not run metric update tasks synchronously
- filtered metric-value requests avoid returning unrelated component metrics
- missing metric values are omitted or represented consistently
- handler returns HTTP `200` with API-level errors for malformed metric requests

UI tests should cover:

- metric metadata parsing
- current-value response parsing
- rendering a compact value list in component details
- graceful empty states when a component has definitions but no current values
- on-demand value loading when selecting a component
- manual refresh behavior that updates values without replacing component selection state

# What assumptions are we making?

- Metric values are best-effort runtime observations, not durable historical time series.
- Cutaway should not become a metrics database.
- The first implementation only needs current values, not range queries.
- Current values are pulled on demand; automatic UI polling is optional follow-up work.
- Current values are cached in-process and updated by handles.
- Periodic update tasks are a convenience, not the only way to update metrics.
- Metric IDs are stable within a running application and should be suitable for UI lookup.
- Units can start as strings, but a typed unit enum may be useful once UI formatting grows.
- Existing metrics libraries should be integrated through adapters rather than direct required dependencies.

# What risks or follow-ups should we keep in mind?

Metric dimensions can make the model much more complex.
For example, `http.requests` may have labels like method, status, route, and instance.
The first version should either omit dimensions or represent them as optional attributes on samples.

Polling current values from the UI can become expensive if the API returns all metrics every time.
The first implementation should include component and metric filters.
Follow-up work may still need a changed-since token, cache headers, or an opt-in refresh interval.

Periodic tasks add lifecycle complexity.
The implementation needs clear shutdown behavior so tests and embedding applications do not leak background threads.

The fixed `ComponentMetrics` fields are already visible in the HTTP API.
Replacing them should be treated as an API evolution and documented clearly.
