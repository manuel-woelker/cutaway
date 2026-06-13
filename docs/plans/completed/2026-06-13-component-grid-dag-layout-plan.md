# What problem are we solving?

The current component graph layout places nodes in a radial layout.
That works for a small demo, but it does not communicate hierarchy well.
Cutaway should instead lay components out as a directed acyclic graph where each component occupies exactly one cell in a grid.

The goal is to make dependency direction and hierarchy easier to scan while keeping the implementation simple enough for the current UI.

# What should the new layout do?

The UI should compute a graph layout from the inventory response:

- treat components and dependencies as a DAG
- assign each component to one grid cell
- use columns for graph depth or hierarchy level
- use rows to separate siblings within the same level
- render dependency edges between grid cells
- keep node dimensions stable so the graph does not shift when labels, status, or selection change

# What is the current status?

The graph model lives in `ui/src/graph/componentGraphModel.ts`.
It currently computes a radial position for each component and resolves dependency IDs into graph edges.

The presentational graph renderer lives in `ui/src/components/ComponentGraph.tsx`.
It renders nodes using the `x` and `y` coordinates produced by the graph model.

# What implementation approach should we use?

Keep layout logic outside UI components.
Replace the radial `layoutComponents` algorithm with a grid-based DAG layout algorithm in `ui/src/graph/componentGraphModel.ts`.

Recommended algorithm:

1. Build incoming and outgoing adjacency maps from dependencies.
2. Assign root nodes, which have no incoming dependencies, to column `0`.
3. Traverse outward from roots and assign each target node to at least `sourceColumn + 1`.
4. For disconnected components, place them in column `0` after root nodes.
5. Group nodes by column.
6. Assign row positions within each column using stable ordering based on the original component order.
7. Convert `(column, row)` into pixel coordinates using fixed cell width and height.

This is not a full graph drawing engine, but it is the right level of complexity for now.
If dependency graphs later need crossing minimization, collapsed groups, or very large graph support, that should be a separate layout iteration.

# How should cycles be handled?

The requested model assumes components form a DAG.
For the first implementation, treat cycles as invalid input for the layout layer.

The layout function should avoid infinite traversal by tracking visited work items.
If a cycle is detected, it should fall back to a deterministic placement rather than hanging the UI.
A pragmatic fallback is to keep already assigned columns and place unresolved nodes in the next available column.

# What tasks are required?

- [x] Record graph-model test coverage decision.
- [x] Replace radial constants with grid constants such as cell width, cell height, node width, node height, and padding.
- [x] Add a graph model function that computes nodes, edges, and graph dimensions together.
- [x] Compute DAG columns from dependency direction.
- [x] Compute stable row positions within each column.
- [x] Update `InventoryWorkspace` to call the new graph layout API.
- [x] Update `ComponentGraph` edge coordinate math so edges connect grid cell boxes cleanly.
- [x] Verify the richer dummy inventory is handled by the grid model through type and build checks.
- [x] Run `pnpm run check`.
- [x] Run `pnpm run build`.
- [x] Run `./scripts/check-code.sh`.

# What was implemented?

The radial layout in `ui/src/graph/componentGraphModel.ts` was replaced with a grid-based graph model.
The new graph model computes node coordinates, dependency edges, and SVG dimensions in one place.

Columns are assigned from dependency direction and optional `layoutHints.level` values.
Dependency direction takes precedence when a level hint would place a target before its source.
Rows are assigned stably within each column based on inventory component order.

`InventoryWorkspace` now consumes the complete graph model, and `ComponentGraph` renders using graph-provided dimensions.
The embedded single-file UI resource was rebuilt so the Rust example serves the updated layout.

# What changed from the original plan?

The repository does not currently have a dedicated UI unit test runner.
Instead of adding new test tooling just for this layout change, verification used TypeScript checking, production UI builds, the single-file UI build, and the Rust repository check.
Adding a focused UI test runner remains useful follow-up work once graph layout behavior becomes more complex.

# What verification was run?

The implementation was verified with:

```bash
cd ui
pnpm run check
pnpm run build
pnpm run build:single
cd ..
./scripts/check-code.sh
```

The single-file UI resource embedded by the Rust handler was refreshed from `ui/dist-single/index.html`.

Manual browser inspection was not performed in this environment.

# What assumptions are we making?

- The input graph is intended to be a DAG.
- Dependency direction should render from source to target, left to right.
- Grid rows do not need advanced crossing minimization in this iteration.
- Components without dependencies can appear in the first column.
- The layout can remain client-side for now.

# What risks or follow-ups should we keep in mind?

The first grid layout may still have edge crossings for complex graphs.
That is acceptable for this iteration if hierarchy is clearer than the radial layout.

If graph size grows significantly, follow-up work should consider:

- viewport panning and zooming
- column and row virtualization
- edge routing around boxes
- explicit group or subsystem lanes
- server-provided hierarchy hints
