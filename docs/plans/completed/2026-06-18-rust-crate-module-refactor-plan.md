# What problem are we solving?

The `cutaway` crate has grown from a small library into several distinct areas:

- HTTP request handling and API envelopes
- component inventory modeling
- metrics definitions and value storage
- task definitions and task execution tracking
- runtime initialization and server integration
- shared ID primitives

Most files currently live directly under `crates/cutaway/src`.
That was fine early on, but the flat layout now makes ownership boundaries harder to see.
The next refactor should organize the crate into logical modules without changing public behavior.

# What should the module layout become?

Use domain-oriented modules with small `mod.rs` files that re-export each domain's public types internally.

Recommended first structure:

```text
crates/cutaway/src/
  api/
    mod.rs
    api_error.rs
    api_request.rs
    api_response.rs
    get_component_inventory_request.rs
    get_metric_values_request.rs
    get_task_executions_request.rs
    handler.rs
    http_request.rs
    http_result.rs
  component/
    mod.rs
    component_model.rs
    component_dependency.rs
    component_id.rs
    component_inventory.rs
    component_layout_hints.rs
  metric/
    mod.rs
    metric_definition.rs
    metric_handle.rs
    metric_id.rs
    metric_snapshot.rs
    metric_value_store.rs
  task/
    mod.rs
    task_definition.rs
    task_execution.rs
    task_execution_id.rs
    task_execution_store.rs
    task_handle.rs
    task_id.rs
  runtime/
    mod.rs
    init.rs
    server.rs
  id_string.rs
  lib.rs
  registry.rs
```

This keeps the current registry as a top-level boundary for now.
The registry currently coordinates components, metrics, and tasks, so moving it into any one domain would make that domain too large.
A later refactor can split registry internals if the coordination logic keeps growing.

# What public API should remain stable?

The refactor should preserve the crate's public exports from `lib.rs`.
External users should still be able to import the same names from `cutaway`, such as:

- `Cutaway`
- `CutawayBuilder`
- `ComponentId`
- `MetricId`
- `MetricHandle`
- `TaskId`
- `TaskHandle`
- `TaskExecutionOutcome`
- `Handler`
- `HttpRequest`
- `HttpResult`
- server types behind the `server` feature

Internal paths may change.
Public JSON request and response shapes must not change.

# What should move first?

Move the lowest-risk leaf modules first:

1. `component/*`
2. `metric/*`
3. `task/*`
4. `api/*`
5. `runtime/*`

After each group moves, update imports and run targeted Rust checks.
This makes path mistakes easier to isolate.

# How should imports be handled?

Prefer domain module imports over reaching into individual files from unrelated domains.

For example:

```rust
use crate::metric::{MetricDefinition, MetricHandle, MetricId};
use crate::task::{TaskDefinition, TaskHandle, TaskId};
```

`lib.rs` should keep public re-exports clear and explicit.
Avoid wildcard public re-exports unless a module is intentionally acting as a stable public facade.

# What should not change?

This should be a pure organization refactor.
Do not change:

- HTTP endpoint semantics
- JSON field names
- task or metric behavior
- runtime initialization behavior
- UI behavior
- CI/release workflow behavior

If behavior changes are discovered as necessary, document them in this plan before implementing them.

# What checklist should guide the refactor?

- [x] Create `component` module directory and move component model files.
- [x] Create `metric` module directory and move metric model/store files.
- [x] Create `task` module directory and move task model/store files.
- [x] Create `api` module directory and move HTTP/API request/response/handler files.
- [x] Create `runtime` module directory and move initialization/server files.
- [x] Update `lib.rs` module declarations and public re-exports.
- [x] Update internal imports to use logical module boundaries.
- [x] Keep `registry.rs` compiling as the cross-domain coordination layer.
- [x] Run `cargo fmt --all --check`.
- [x] Run `cargo test --workspace --all-targets --all-features`.
- [x] Run `nao check`.
- [x] Move this plan to `docs/plans/completed` after verification passes.

# What risks should we watch?

- `include_str!("../ui/dist/index.html")` in the handler is path-sensitive and will break when `handler.rs` moves into `api/`.
  The new path should be updated carefully and verified in a clean build after `pnpm run build:single`.
- Feature-gated server exports can break if `server.rs` moves without preserving `#[cfg(feature = "server")]` boundaries.
- Public re-export drift can silently make downstream code more annoying even when crate tests pass.
- Rust module privacy can become too tight when files move into submodules.
  Prefer small module facades over making unrelated internals public.

# What assumptions are we making?

- The refactor should happen before adding more major domains.
- Keeping `registry.rs` top-level is acceptable for this pass.
- The crate root remains the public facade for user-facing types.
- No new tests should be needed unless the move exposes a missing behavior check.
  Existing tests plus `nao check` should catch path, feature, and public API regressions.

# How should this be verified?

Verification should confirm both behavior and packaging-sensitive paths:

- run `cargo fmt --all --check`
- run `cargo test --workspace --all-targets --all-features`
- run `cd ui && pnpm run build:single` before Rust checks when validating the embedded UI path
- run `nao check`

If the embedded UI include path changes, also confirm that `cargo package -p cutaway --allow-dirty --list` still includes `ui/dist/index.html` after building the UI.
