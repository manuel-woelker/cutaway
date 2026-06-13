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

- [ ] Add a typed UI state model for hash-backed state.
- [ ] Add hash parse and serialize helpers using `URLSearchParams`.
- [ ] Preserve unknown state keys when updating `selectedComponent`.
- [ ] Add a `hashchange` listener path for external URL changes.
- [ ] Wire `InventoryWorkspace` selection state to the hash state helpers.
- [ ] Ensure invalid or missing component IDs fall back to the first available component.
- [ ] Ensure selecting a component updates the URL hash and lets `hashchange` update in-memory state.
- [ ] Keep presentational components free of URL parsing logic.
- [ ] Run `pnpm run check`.
- [ ] Run `pnpm run build`.
- [ ] Run `pnpm run build:single`.
- [ ] Refresh the embedded Rust UI resource from `ui/dist-single/index.html`.
- [ ] Run `./scripts/check-code.sh`.

# What verification should be done?

Use automated checks:

```bash
cd ui
pnpm run check
pnpm run build
pnpm run build:single
cd ..
./scripts/check-code.sh
```

Manual verification should cover:

- opening the UI with no hash selects the first component
- selecting a component updates `window.location.hash`
- reloading with a valid selected component hash restores that selection
- reloading with an invalid selected component hash falls back cleanly
- editing the hash manually updates selection when the ID is valid
- the embedded single-file UI resource is refreshed after the UI build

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
