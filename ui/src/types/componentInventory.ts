/** Health state reported by the Cutaway inventory API. */
export type ComponentStatus = "healthy" | "degraded" | "busy" | "unknown";

/** Static metadata for a metric exposed by a component. */
export type MetricDefinition = {
  id: string;
  componentId: string;
  label: string;
  description: string;
  unit: string;
};

/** Current value for a metric. */
export type MetricSample = {
  metricId: string;
  componentId: string;
  value: number;
  updatedAt: number;
};

/** Current metric values returned by the Cutaway service. */
export type MetricSnapshot = {
  generatedAt: number;
  values: MetricSample[];
};

/** Static metadata for a task exposed by a component. */
export type TaskDefinition = {
  id: string;
  componentId: string;
  label: string;
  description: string;
};

/** Outcome recorded for a task execution. */
export type TaskExecutionOutcome = "success" | "failure" | "cancelled";

/** Event generated during a task execution. */
export type TaskExecutionEvent = {
  timestamp: number;
  eventType: "started" | "message" | "progress" | "finished";
  message?: string;
  fields?: Record<string, string>;
};

/** One concrete execution of a task. */
export type TaskExecution = {
  id: string;
  taskId: string;
  componentId: string;
  startedAt: number;
  finishedAt?: number;
  parameters?: Record<string, string>;
  events?: TaskExecutionEvent[];
  outcome?: TaskExecutionOutcome;
  result?: Record<string, string>;
};

/** Recent task executions returned by the Cutaway service. */
export type TaskExecutionSnapshot = {
  generatedAt: number;
  executions: TaskExecution[];
};

/** Component node returned by the inventory API. */
export type InventoryComponent = {
  id: string;
  name: string;
  status: ComponentStatus;
  description?: string;
  tags?: string[];
  layoutHints?: {
    level?: number;
  };
  metrics?: MetricDefinition[];
  tasks?: TaskDefinition[];
  configuration?: Record<string, string>;
  keyConfiguration?: Record<string, string>;
};

/** Directed dependency edge returned by the inventory API. */
export type InventoryDependency = {
  from: string;
  to: string;
  label?: string;
};

/** Graph-ready inventory snapshot returned by the Cutaway service. */
export type ComponentInventory = {
  inventoryId: string;
  generatedAt: string;
  environment: string;
  components: InventoryComponent[];
  dependencies: InventoryDependency[];
};

/** Application-level error envelope returned by the Cutaway service. */
export type ApiError = {
  code: string;
  message: string;
};

/** Standard Cutaway API response envelope. */
export type ApiResponse<T> = {
  error: ApiError | null;
  data: T | null;
};
