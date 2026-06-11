import { For, createMemo, createSignal } from "solid-js";

type ComponentKind = "service" | "database" | "queue" | "worker" | "gateway";

type ComponentNode = {
  id: string;
  name: string;
  kind: ComponentKind;
  status: "healthy" | "degraded" | "busy";
  x: number;
  y: number;
  description: string;
  metrics: {
    latencyMs: number;
    requestsPerMinute: number;
    errorRate: number;
  };
};

type ComponentEdge = {
  from: string;
  to: string;
  label: string;
};

const components: ComponentNode[] = [
  {
    id: "edge",
    name: "API Gateway",
    kind: "gateway",
    status: "healthy",
    x: 80,
    y: 220,
    description: "Terminates external traffic and routes requests into the system.",
    metrics: { latencyMs: 18, requestsPerMinute: 1850, errorRate: 0.03 },
  },
  {
    id: "auth",
    name: "Identity Service",
    kind: "service",
    status: "healthy",
    x: 330,
    y: 110,
    description: "Validates sessions, tokens, and service-to-service credentials.",
    metrics: { latencyMs: 24, requestsPerMinute: 920, errorRate: 0.08 },
  },
  {
    id: "catalog",
    name: "Component Catalog",
    kind: "service",
    status: "busy",
    x: 330,
    y: 330,
    description: "Stores discovered components and their dependency relationships.",
    metrics: { latencyMs: 41, requestsPerMinute: 1320, errorRate: 0.14 },
  },
  {
    id: "worker",
    name: "Inspector Worker",
    kind: "worker",
    status: "busy",
    x: 600,
    y: 220,
    description: "Collects runtime snapshots from configured systems.",
    metrics: { latencyMs: 72, requestsPerMinute: 430, errorRate: 0.22 },
  },
  {
    id: "events",
    name: "Event Stream",
    kind: "queue",
    status: "healthy",
    x: 600,
    y: 420,
    description: "Buffers topology changes and metric updates for downstream views.",
    metrics: { latencyMs: 9, requestsPerMinute: 2100, errorRate: 0.01 },
  },
  {
    id: "store",
    name: "Runtime Store",
    kind: "database",
    status: "degraded",
    x: 860,
    y: 250,
    description: "Persists component state, metric samples, and inspection history.",
    metrics: { latencyMs: 116, requestsPerMinute: 760, errorRate: 1.4 },
  },
];

const dependencies: ComponentEdge[] = [
  { from: "edge", to: "auth", label: "authenticates" },
  { from: "edge", to: "catalog", label: "queries" },
  { from: "catalog", to: "worker", label: "dispatches" },
  { from: "worker", to: "events", label: "publishes" },
  { from: "worker", to: "store", label: "writes snapshots" },
  { from: "events", to: "store", label: "persists" },
  { from: "auth", to: "store", label: "reads policy" },
];

const statusLabels = {
  healthy: "Healthy",
  degraded: "Degraded",
  busy: "Busy",
} satisfies Record<ComponentNode["status"], string>;

const kindLabels = {
  service: "Service",
  database: "Database",
  queue: "Queue",
  worker: "Worker",
  gateway: "Gateway",
} satisfies Record<ComponentKind, string>;

function App() {
  const [selectedId, setSelectedId] = createSignal("catalog");

  const selectedComponent = createMemo(
    () => components.find((component) => component.id === selectedId()) ?? components[0],
  );

  const nodeById = createMemo(() => new Map(components.map((component) => [component.id, component])));

  const visibleEdges = createMemo(() =>
    dependencies
      .map((dependency) => ({
        ...dependency,
        source: nodeById().get(dependency.from),
        target: nodeById().get(dependency.to),
      }))
      .filter(
        (dependency): dependency is ComponentEdge & { source: ComponentNode; target: ComponentNode } =>
          Boolean(dependency.source && dependency.target),
      ),
  );

  return (
    <main class="app-shell">
      <section class="workspace" aria-label="Component graph workspace">
        <header class="top-bar">
          <div>
            <p class="eyebrow">Cutaway</p>
            <h1>Component Graph</h1>
          </div>
          <div class="summary-strip" aria-label="System summary">
            <span>{components.length} components</span>
            <span>{dependencies.length} dependencies</span>
            <span>Client-side sample</span>
          </div>
        </header>

        <div class="content-grid">
          <section class="graph-panel" aria-label="System component graph">
            <svg class="graph" viewBox="0 0 1040 560" role="img" aria-labelledby="graph-title">
              <title id="graph-title">Example graph of runtime components and dependencies</title>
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

              <For each={visibleEdges()}>
                {(edge) => (
                  <g class="edge">
                    <line
                      x1={edge.source.x + 82}
                      y1={edge.source.y + 34}
                      x2={edge.target.x + 10}
                      y2={edge.target.y + 34}
                      marker-end="url(#arrow)"
                    />
                    <text
                      x={(edge.source.x + edge.target.x) / 2 + 44}
                      y={(edge.source.y + edge.target.y) / 2 + 20}
                    >
                      {edge.label}
                    </text>
                  </g>
                )}
              </For>

              <For each={components}>
                {(component) => (
                  <g
                    classList={{
                      node: true,
                      selected: selectedId() === component.id,
                      [component.kind]: true,
                      [component.status]: true,
                    }}
                    role="button"
                    tabindex="0"
                    aria-label={`${component.name}, ${kindLabels[component.kind]}, ${
                      statusLabels[component.status]
                    }`}
                    transform={`translate(${component.x} ${component.y})`}
                    onClick={() => setSelectedId(component.id)}
                    onKeyDown={(event) => {
                      if (event.key === "Enter" || event.key === " ") {
                        event.preventDefault();
                        setSelectedId(component.id);
                      }
                    }}
                  >
                    <rect width="170" height="76" rx="8" />
                    <circle cx="22" cy="25" r="7" />
                    <text class="node-title" x="42" y="29">
                      {component.name}
                    </text>
                    <text class="node-meta" x="18" y="55">
                      {kindLabels[component.kind]} · {statusLabels[component.status]}
                    </text>
                  </g>
                )}
              </For>
            </svg>
          </section>

          <aside class="details-panel" aria-label="Selected component details">
            <div class="status-row">
              <span class={`status-dot ${selectedComponent().status}`} />
              <span>{statusLabels[selectedComponent().status]}</span>
            </div>
            <h2>{selectedComponent().name}</h2>
            <p>{selectedComponent().description}</p>

            <dl class="metrics">
              <div>
                <dt>Kind</dt>
                <dd>{kindLabels[selectedComponent().kind]}</dd>
              </div>
              <div>
                <dt>Latency</dt>
                <dd>{selectedComponent().metrics.latencyMs} ms</dd>
              </div>
              <div>
                <dt>Traffic</dt>
                <dd>{selectedComponent().metrics.requestsPerMinute.toLocaleString()} rpm</dd>
              </div>
              <div>
                <dt>Error rate</dt>
                <dd>{selectedComponent().metrics.errorRate}%</dd>
              </div>
            </dl>
          </aside>
        </div>
      </section>
    </main>
  );
}

export default App;
