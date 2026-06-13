# What problem are we solving?

The UI currently keeps view state only in memory.
If a user selects a component and refreshes the page or shares the URL, that selected component is lost.

The UI should persist view state in the URL hash so links can preserve the current view without requiring server-side routing.
For the first implementation, the selected component should be stored in the hash.

# What should the hash format look like?

Use an extensible key-value format rather than a one-off component ID.

Recommended initial format:

```text
#state=selectedComponent%3Dapi-gateway
```

The decoded `state` value is URL search parameter syntax:

```text
selectedComponent=api-gateway
```

This gives us a stable outer hash key and an extensible inner state payload.
Future fields can be added without changing the top-level hash contract:

```text
#state=selectedComponent%3Dapi-gateway%26zoom%3D1.2%26panX%3D40
```

# Why not use a plain hash like `#api-gateway`?

A plain hash is simple, but it paints us into a corner.
The next persisted state field would require changing the format and handling migration immediately.

Using `#state=...` keeps the URL format explicit and leaves room for additional state such as graph zoom, pan position, filters, expanded groups, or selected tab.

# What should be persisted first?

Persist:

- `selectedComponent`: the selected component ID

Do not persist yet:

- graph pan or zoom
- filters
- selected metric panels
- layout mode
- hover state

# What implementation approach should we use?

Keep hash parsing and serialization outside the presentational components.
Add a small UI state module, likely under `ui/src/state`, that owns:

- parsing `window.location.hash`
- serializing state back into `window.location.hash`
- listening to `hashchange`
- exposing typed state helpers for Solid components

`InventoryWorkspace` should use that module to initialize and update `selectedId`.
The graph and details components should stay unaware of URL mechanics.

# How should selection behave?

When inventory loads:

- read `selectedComponent` from the hash
- if it matches an available component ID, select it
- if it does not match, select the first available component
- if there are no components, leave selection empty

When the user selects a component:

- update the hash state
- let the resulting `hashchange` update the in-memory selected ID
- preserve any unknown hash state keys where reasonable

When the hash changes externally:

- update the selected component if the new value matches the inventory
- ignore invalid component IDs instead of breaking the UI

# What tasks are required?

- [x] Add a typed UI state model for hash-backed state.
- [x] Add hash parse and serialize helpers using `URLSearchParams`.
- [x] Preserve unknown state keys when updating `selectedComponent`.
- [x] Add a `hashchange` listener path for external URL changes.
- [x] Wire `InventoryWorkspace` selection state to the hash state helpers.
- [x] Ensure invalid or missing component IDs fall back to the first available component.
- [x] Ensure selecting a component updates the URL hash and lets `hashchange` update in-memory state.
- [x] Keep presentational components free of URL parsing logic.
- [x] Run `pnpm run check`.
- [x] Run `pnpm run build`.
- [x] Run `pnpm run build:single`.
- [x] Refresh the embedded Rust UI resource from `ui/dist-single/index.html`.
- [x] Run `./scripts/check-code.sh`.

# What was implemented?

The UI now has a dedicated hash state module at `ui/src/state/hashUiState.ts`.
It parses `#state=...`, serializes `selectedComponent`, preserves unknown state payload keys, and exposes a `hashchange` subscription helper.

`InventoryWorkspace` now reads the selected component from hash state.
User selection writes to `window.location.hash`, and the resulting `hashchange` updates in-memory selection state.
Presentational components remain unaware of URL parsing.

If the hash is missing or references an unavailable component, the first available component is selected.

# What changed from the original plan?

Manual browser verification was not performed in this environment.
The implementation was verified with automated type/build checks and by refreshing the embedded single-file UI resource.

# What verification was run?

The following checks were run:

```bash
cd ui
pnpm run check
pnpm run build
pnpm run build:single
cd ..
./scripts/check-code.sh
```

The embedded single-file UI resource was refreshed from `ui/dist-single/index.html`.

# What assumptions are we making?

- The UI runs in a browser environment when hash state is active.
- Server-side rendering is not required.
- The hash state format does not need to be human-perfect, but it should be inspectable and stable.
- Unknown fields should not be discarded unless the hash is malformed enough that preserving them is unsafe.

# What risks or follow-ups should we keep in mind?

Hash updates should create browser history entries so the back button can move through prior selections.
Selection handlers should not use `history.replaceState`.
They should update `window.location.hash` and let the `hashchange` listener update in-memory state.

Future state fields may need validation rules and size limits.
If state grows beyond small view preferences, consider compressing the payload or moving non-shareable state to local storage.
