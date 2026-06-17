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
