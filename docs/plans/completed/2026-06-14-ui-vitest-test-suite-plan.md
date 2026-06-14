# What problem are we solving?

The UI currently relies on TypeScript checks, production builds, and repository-level checks, but it has no focused automated tests for UI logic or component behavior.
This leaves graph layout, hash-state persistence, API client behavior, and detail rendering vulnerable to regressions.

The goal is to add a comprehensive Vitest-based UI test suite that is fast, readable, and maintainable enough to run as part of normal development and CI checks.

# What should the test suite cover?

The first test suite should focus on deterministic code paths and high-value UI behavior:

- graph layout model behavior in `ui/src/graph/componentGraphModel.ts`
- hash URL state parsing and writing in `ui/src/state/hashUiState.ts`
- inventory API client success and error handling in `ui/src/api/componentInventoryClient.ts`
- Solid component rendering for graph nodes, selected component details, loading/error states, and configuration display
- regression coverage for recent layout requirements such as measured node widths, edge-label spacing, key configuration labels, and hidden health text in graph nodes

This plan intentionally does not add full browser end-to-end tests. Vitest should be the primary fast feedback loop.

# What testing approach should be used?

Use Vitest with a DOM-capable test environment for component tests and plain Node tests for pure logic where possible.

Recommended libraries:

- `vitest` for test runner, assertions, mocks, and coverage
- `@solidjs/testing-library` for Solid component rendering and user-facing queries
- `jsdom` or `happy-dom` for DOM tests, choosing the option that works best with Solid Testing Library and fast execution

Prefer readable tests that assert behavior through public surfaces:

- use fixtures/builders for inventory data instead of large inline objects
- test graph model output through named expectations such as node width, column position, and edge spacing
- query rendered UI by role/text/label where practical
- avoid snapshot-heavy tests unless they protect a small, stable structure
- keep tests colocated near the code they cover when that improves discoverability

# What implementation order should we follow?

- [x] Add Vitest and Solid testing dependencies to `ui/package.json`.
- [x] Add a `ui/vitest.config.ts` or equivalent configuration with a fast DOM test environment.
- [x] Add `test`, `test:watch`, and optional `test:coverage` scripts to `ui/package.json`.
- [x] Add reusable UI test fixtures/builders for component inventory data.
- [x] Add graph model tests for DAG column assignment, layout hints, measured node widths, key configuration labels, and edge-label gap sizing.
- [x] Add hash state tests for empty hashes, selected component encoding, decoding, and hash-change behavior assumptions.
- [x] Add API client tests that mock `fetch` for success, API error envelopes, missing data, and network/JSON failures where appropriate.
- [x] Add component tests for `ComponentDetails`, including compact configuration rows and absence of the removed `Updated` field.
- [x] Add component tests for `ComponentGraph`, including node title rendering, key configuration rendering, accessible labels, centered edge labels, and no visible health text labels.
- [x] Add `InventoryWorkspace` tests for initial selection, invalid hash fallback, and selection updates through hash changes.
- [x] Wire UI tests into the repository check flow, either by adding a `.nao` task dependency or extending the existing UI check path.
- [x] Run and document verification commands.

# How should text measurement be tested?

The graph layout uses browser text measurement through canvas where available and a deterministic fallback outside the browser.
Tests should avoid depending on exact browser font metrics unless the canvas context is explicitly mocked.

Recommended approach:

- unit-test the pure fallback behavior in a no-DOM path if it is exported or testable through a small helper
- mock `HTMLCanvasElement.prototype.getContext` in targeted graph model tests to return deterministic `measureText` widths
- assert relative behavior, such as "longer label produces wider node" and "wide edge label increases the gap after the source column"
- avoid brittle pixel-perfect expectations except where the mocked measurer makes the expected value obvious

# How should the tests stay maintainable?

- Use small fixtures with clear names like `component`, `dependency`, and `inventory`.
- Keep each test focused on one behavior.
- Prefer assertions that describe user-visible or API-visible behavior.
- Avoid testing Solid implementation details such as signal internals.
- Keep test setup helpers boring and explicit; do not introduce a complex testing DSL.
- Name tests in plain English, for example `uses the selected component from the hash when it exists`.

# How should verification work?

Verification should include:

- [x] `cd ui && pnpm run test`
- [x] `cd ui && pnpm run check`
- [x] `cd ui && pnpm run build`
- [x] `nao check`

If coverage is added:

- [x] `cd ui && pnpm run test:coverage`

# What assumptions are we making?

- Vitest is the preferred test runner for the UI.
- The UI test suite should stay fast enough to run during normal development.
- Browser-level Playwright tests are out of scope for this plan unless Vitest coverage exposes a gap that cannot be tested well in DOM/unit tests.
- Generated UI bundle output remains ignored by Git; tests should target source behavior, not generated artifacts.
- Network access may be needed once to install test dependencies, but tests themselves should not require network access.

# What risks should we watch?

- Canvas text measurement can be brittle if tests depend on real font metrics.
- Component tests can become noisy if they assert implementation structure instead of behavior.
- Hash-state tests can accidentally mutate global `window.location`; isolate and restore global state carefully.
- API client tests should mock `fetch` directly and avoid relying on a running Rust server.

# What was implemented?

The UI now has a Vitest suite with jsdom, Solid Testing Library, shared inventory fixtures, graph layout tests, hash-state tests, API client tests, and component tests for details, graph rendering, and workspace selection behavior.
The `.nao` check graph runs `pnpm run test` through a dedicated `ui-test` task.

Coverage tooling was added through `@vitest/coverage-v8` and `pnpm run test:coverage`, but coverage thresholds are intentionally not enforced yet.
