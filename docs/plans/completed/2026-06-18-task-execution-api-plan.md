# What problem are we solving?

Cutaway can currently describe components, dependencies, configuration, and metrics.
It does not yet have a first-class way to describe short-running work happening inside the inspected process.

The new concept should model tasks as reusable definitions and task executions as concrete runtime instances.
This lets Cutaway answer questions such as:

- what kinds of work can this component run?
- what task executions are currently active or recently completed?
- what parameters did an execution use?
- what happened during the execution?
- did the execution succeed, fail, or produce a useful result?

The first plan should focus on the user-facing API shape.
Implementation details such as storage, retention, HTTP request shape, UI layout, and concurrency can be handled after the public model is clear.

# What should a task represent?

A task should represent the general concept of a short-running execution block inside the process.
It should be stable enough to appear in inventory and be referenced by many executions.

Initial task fields:

- `TaskId`
- `label`
- optional `description`
- optional owning `ComponentId`
- optional tags or category later, if needed

Example tasks:

- `http.request`
- `cache.refresh`
- `queue.message.process`
- `database.migration.step`

Tasks should not represent long-lived services.
A background worker component can exist as a component; each job it runs can be a task execution.

# What should a task execution represent?

A task execution should represent one actual run of a task.
It should reference the stable task definition and carry runtime-specific information.

Initial task execution fields:

- `TaskExecutionId`
- `TaskId`
- `startedAt`
- optional `finishedAt`
- `parameters`, as non-secret key-value pairs
- ordered `events`
- optional `outcome`
- optional `result`

Task executions are intentionally more dynamic than task definitions.
The UI should be able to show running executions and recent completed executions without changing the component graph model itself.

# What events should task executions contain?

Task execution events should be timestamped facts generated during the execution.

Initial event fields:

- `timestamp`
- `eventType`
- optional `message`
- optional `fields`, as non-secret key-value pairs

Initial event types:

- `started`
- `message`
- `progress`
- `finished`

The event model should stay simple in the first version.
Avoid turning it into a general logging framework.
Events should be concise and scoped to the execution they describe.

# What outcomes and results should be supported?

Outcomes should describe whether the execution completed successfully.

Initial outcomes:

- `success`
- `failure`
- `cancelled`

The result should be optional and intentionally small.
It should support practical values such as:

- HTTP status code
- count of processed records
- target resource ID
- short result message

The first version can model results as key-value pairs.
This avoids committing too early to a typed result hierarchy.

# What should the public Rust API feel like?

Registering a task should feel similar to registering metrics: task metadata is declared near the component that owns it, and the returned handle is used to begin executions.

Unlike metric handles, task handles should carry a cheap internal reference to the Cutaway task execution store.
That keeps user code from having to pass the `Cutaway` instance around just to start a task execution.
The handle should not store the full `Cutaway` runtime; it should store only the minimal shared execution context needed to record task executions.

Example task registration:

```rust
let http_request = cutaway.register_component(|component| {
    component.set_id("api-gateway");
    component.set_name("API Gateway");

    component.register_task(|task| {
        task.set_id("api-gateway.http.request");
        task.set_label("HTTP request");
        task.set_description("Handles one inbound HTTP request.");
    })
});
```

Starting and finishing a task execution should make the common path pleasant:

```rust
let mut execution = http_request.begin_execution();
execution.set_parameter("method", "GET");
execution.set_parameter("path", "/catalog");
execution.message("Routing request to component catalog.");

let status = handle_request();

execution.set_result("http.status", status.to_string());
execution.finish_success();
```

Failures should be explicit and easy to record:

```rust
let mut execution = cache_refresh.begin_execution();
execution.set_parameter("cache", "products");

match refresh_cache() {
    Ok(count) => {
        execution.set_result("entries", count.to_string());
        execution.finish_success();
    }
    Err(error) => {
        execution.message(format!("Refresh failed: {error}"));
        execution.finish_failure();
    }
}
```

RAII should be considered, but it must not hide important outcomes.
A dropped execution could be marked as `cancelled` or `failure` if it was never explicitly finished, but that behavior should be deliberate and documented.

Possible scoped helper on the task handle:

```rust
let response = http_request.run_execution(|execution| {
    execution.set_parameter("method", "POST");
    execution.set_parameter("path", "/orders");

    let response = create_order()?;

    execution.set_result("http.status", response.status().to_string());
    Ok(response)
})?;
```

The helper can infer `success` or `failure` from the closure result, but the lower-level explicit API should exist first.

The explicit method name `begin_execution()` is preferred over `start()` because it makes the relationship between a task definition and a task execution clear at call sites.
It also leaves room for future task-handle methods that inspect metadata or execution history without making every method sound like it mutates runtime state.

# What data should be safe to expose?

Task parameters, events, and results must be treated as developer-facing observability data, not as a raw dump of application internals.

The API should clearly document that users must not record:

- secrets
- access tokens
- passwords
- full request bodies
- raw customer data
- unredacted headers

The first API should only accept strings for parameters and result fields.
This nudges users toward short summaries instead of arbitrary structured payloads.

# How should task information be retrieved and displayed?

The first UI/API design should separate task definitions from task executions.

Task definitions can be included in component inventory, similar to metric definitions.
Task executions should be retrieved separately because they change frequently and may need retention limits.

Recommended first retrieval shape:

- inventory optionally includes task definitions
- a separate request retrieves recent or active task executions
- filters can include `taskIds`, `componentIds`, `outcome`, and a limit

The UI should initially display:

- task definitions in the selected component details panel
- active/recent executions for the selected component or selected task
- execution parameters as compact key-value rows
- execution events as a timestamped timeline
- outcome and result as a compact summary

Avoid putting task executions directly on graph nodes in the first version unless there is a small high-signal count, such as active executions.

# What implementation choices were made?

The implementation uses a direct in-process task execution store protected by a lock.
Task execution updates do not use the metrics channel.
That keeps the first version straightforward and preserves the user-facing API shape for a later internal storage change.

Implemented choices:

- task definitions are stored with component descriptions in the registry
- task handles carry the task ID, component ID, and shared execution store
- `begin_execution()` creates a `TaskExecution` record immediately
- unfinished dropped executions are marked `cancelled`
- `getTaskExecutions` retrieves active and recent executions with filters
- the UI displays task definitions and recent task executions in the selected component details panel

Retention remains simple in the first implementation: executions are retained in memory for the lifetime of the registry.
Bounded retention can be added later without changing the public task handle API.

# What checklist should guide the first implementation?

- [x] Add task ID and task execution ID newtypes.
- [x] Add task definition builder API on component registration.
- [x] Make task handles cloneable and store the minimal shared execution context needed for `begin_execution()`.
- [x] Add task execution handle API for parameters, events, outcome, and result.
- [x] Add examples showing explicit start/finish usage.
- [x] Decide and document drop behavior for unfinished task executions.
- [x] Add inventory representation for task definitions.
- [x] Add retrieval representation for active/recent task executions.
- [x] Add HTTP API documentation for task definitions and executions.
- [x] Add UI display for task definitions in component details.
- [x] Add UI display for selected task execution details.
- [x] Add tests for successful, failed, and unfinished executions.
- [x] Run `nao check`.

# What assumptions and open questions remain?

- Task executions are short-running and should not replace components for long-lived services.
- Parameters, events, and results are non-secret summaries.
- The first result representation can be string key-value pairs.
- The first UI can focus on selected-component details rather than graph-wide task visualization.
- Retention is currently in-memory for the registry lifetime.
- Task execution updates currently use a direct lock-protected store.
- Unfinished dropped executions become `cancelled`.

# How should this be verified?

Verification should include both API-level tests and UI behavior tests once implementation begins.

Planned verification:

- colocated Rust tests for registering task definitions
- Rust tests for successful, failed, and dropped/unfinished executions
- HTTP handler tests for task inventory and execution retrieval
- UI tests for rendering task definitions and execution timelines
- `nao check`
