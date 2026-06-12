import { For, Match, Show, Switch, createEffect, createMemo, createResource, createSignal } from "solid-js";

type ComponentStatus = "healthy" | "degraded" | "busy" | "unknown";

type ComponentMetrics = {
  latencyMs: number;
  requestsPerMinute: number;
  errorRate: number;
};

type InventoryComponent = {
  id: string;
  name: string;
  status: ComponentStatus;
  description?: string;
  tags?: string[];
  metrics?: ComponentMetrics;
  configuration?: Record<string, string>;
};

type InventoryDependency = {
  from: string;
  to: string;
  label?: string;
};

type ComponentInventory = {
  inventoryId: string;
  generatedAt: string;
  environment: string;
  components: InventoryComponent[];
  dependencies: InventoryDependency[];
};

type ApiError = {
  code: string;
  message: string;
};

type ApiResponse<T> = {
  error: ApiError | null;
  data: T | null;
};

type GraphNode = InventoryComponent & {
  x: number;
  y: number;
};

type GraphEdge = InventoryDependency & {
  source: GraphNode;
  target: GraphNode;
};

const statusLabels = {
  healthy: "Healthy",
  degraded: "Degraded",
  busy: "Busy",
  unknown: "Unknown",
} satisfies Record<ComponentStatus, string>;

const graphWidth = 1040;
const graphHeight = 560;
const nodeWidth = 190;
const nodeHeight = 76;

async function fetchComponentInventory(): Promise<ComponentInventory> {
  const response = await fetch("/cutaway", {
    method: "POST",
    headers: {
      "content-type": "application/json",
    },
    body: JSON.stringify({
      type: "getComponentInventory",
      environment: "local",
      includeMetrics: true,
      includeConfiguration: true,
    }),
  });

  const payload = (await response.json()) as ApiResponse<ComponentInventory>;

  if (payload.error) {
    throw new Error(payload.error.message);
  }

  if (!payload.data) {
    throw new Error("Inventory response did not include data");
  }

  return payload.data;
}

function App() {
  const [inventory] = createResource(fetchComponentInventory);
  const [selectedId, setSelectedId] = createSignal<string>();

  const graphNodes = createMemo(() => layoutComponents(inventory()?.components ?? []));
  const graphEdges = createMemo(() => {
    const nodeById = new Map(graphNodes().map((component) => [component.id, component]));

    return (inventory()?.dependencies ?? [])
      .map((dependency) => ({
        ...dependency,
        source: nodeById.get(dependency.from),
        target: nodeById.get(dependency.to),
      }))
      .filter(
        (dependency): dependency is GraphEdge => Boolean(dependency.source && dependency.target),
      );
  });

  createEffect(() => {
    const nodes = graphNodes();
    const currentSelection = selectedId();

    if (nodes.length > 0 && !nodes.some((node) => node.id === currentSelection)) {
      setSelectedId(nodes[0].id);
    }
  });

  const selectedComponent = createMemo(() => {
    const nodes = graphNodes();
    return nodes.find((component) => component.id === selectedId()) ?? nodes[0];
  });

  return (
    <main class="app-shell">
      <section class="workspace" aria-label="Component graph workspace">
        <header class="top-bar">
          <div>
            <p class="eyebrow">Cutaway</p>
            <h1>Component Graph</h1>
          </div>
          <div class="summary-strip" aria-label="System summary">
            <span>{inventory()?.components.length ?? 0} components</span>
            <span>{inventory()?.dependencies.length ?? 0} dependencies</span>
            <span>{inventory()?.environment ?? "Loading"}</span>
          </div>
        </header>

        <Switch>
          <Match when={inventory.loading}>
            <section class="state-panel" aria-live="polite">
              <h2>Loading inventory</h2>
              <p>Waiting for the Cutaway service response.</p>
            </section>
          </Match>
          <Match when={inventory.error}>
            {(error) => (
              <section class="state-panel error" role="alert">
                <h2>Inventory unavailable</h2>
                <p>{String(error().message ?? error())}</p>
              </section>
            )}
          </Match>
          <Match when={inventory()}>
            <div class="content-grid">
              <section class="graph-panel" aria-label="System component graph">
                <svg class="graph" viewBox={`0 0 ${graphWidth} ${graphHeight}`} role="img" aria-labelledby="graph-title">
                  <title id="graph-title">Runtime components and dependencies</title>
                  <defs>
                    <marker
                      id="arrow"
                      markerHeight="10"
                      markerWidth="10"
                      orient="auto"
                      refX="9"
                      refY="5"
                      viewBox="0 0 10 10"
                    >
                      <path d="M 0 0 L 10 5 L 0 10 z" />
                    </marker>
                  </defs>

                  <For each={graphEdges()}>
                    {(edge) => (
                      <g class="edge">
                        <line
                          x1={edge.source.x + nodeWidth - 8}
                          y1={edge.source.y + nodeHeight / 2}
                          x2={edge.target.x + 8}
                          y2={edge.target.y + nodeHeight / 2}
                          marker-end="url(#arrow)"
                        />
                        <text
                          x={(edge.source.x + edge.target.x) / 2 + nodeWidth / 2}
                          y={(edge.source.y + edge.target.y) / 2 + 24}
                        >
                          {edge.label ?? "depends on"}
                        </text>
                      </g>
                    )}
                  </For>

                  <For each={graphNodes()}>
                    {(component) => (
                      <g
                        classList={{
                          node: true,
                          selected: selectedId() === component.id,
                          [component.status]: true,
                        }}
                        role="button"
                        tabindex="0"
                        aria-label={`${component.name}, ${statusLabels[component.status]}`}
                        transform={`translate(${component.x} ${component.y})`}
                        onClick={() => setSelectedId(component.id)}
                        onKeyDown={(event) => {
                          if (event.key === "Enter" || event.key === " ") {
                            event.preventDefault();
                            setSelectedId(component.id);
                          }
                        }}
                      >
                        <rect width={nodeWidth} height={nodeHeight} rx="8" />
                        <circle cx="22" cy="25" r="7" />
                        <text class="node-title" x="42" y="29">
                          {component.name}
                        </text>
                        <text class="node-meta" x="18" y="55">
                          {statusLabels[component.status]}
                        </text>
                      </g>
                    )}
                  </For>
                </svg>
              </section>

              <Show when={selectedComponent()}>
                {(component) => (
                  <aside class="details-panel" aria-label="Selected component details">
                    <div class="status-row">
                      <span class={`status-dot ${component().status}`} />
                      <span>{statusLabels[component().status]}</span>
                    </div>
                    <h2>{component().name}</h2>
                    <p>{component().description ?? "No description available."}</p>

                    <dl class="metrics">
                      <Show when={component().metrics}>
                        {(metrics) => (
                          <>
                            <div>
                              <dt>Latency</dt>
                              <dd>{metrics().latencyMs} ms</dd>
                            </div>
                            <div>
                              <dt>Traffic</dt>
                              <dd>{metrics().requestsPerMinute.toLocaleString()} rpm</dd>
                            </div>
                            <div>
                              <dt>Error rate</dt>
                              <dd>{metrics().errorRate}%</dd>
                            </div>
                          </>
                        )}
                      </Show>
                      <div>
                        <dt>Updated</dt>
                        <dd>{inventory()?.generatedAt ?? "Unknown"}</dd>
                      </div>
                    </dl>
                  </aside>
                )}
              </Show>
            </div>
          </Match>
        </Switch>
      </section>
    </main>
  );
}

function layoutComponents(components: InventoryComponent[]): GraphNode[] {
  if (components.length === 0) {
    return [];
  }

  if (components.length === 1) {
    return [{ ...components[0], x: graphWidth / 2 - nodeWidth / 2, y: graphHeight / 2 - nodeHeight / 2 }];
  }

  const centerX = graphWidth / 2 - nodeWidth / 2;
  const centerY = graphHeight / 2 - nodeHeight / 2;
  const radiusX = 340;
  const radiusY = 175;

  return components.map((component, index) => {
    const angle = (index / components.length) * Math.PI * 2 - Math.PI / 2;

    return {
      ...component,
      x: Math.round(centerX + Math.cos(angle) * radiusX),
      y: Math.round(centerY + Math.sin(angle) * radiusY),
    };
  });
}

export default App;
