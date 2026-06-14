/** Health state reported by the Cutaway inventory API. */
export type ComponentStatus = "healthy" | "degraded" | "busy" | "unknown";

/** Lightweight runtime metrics for a component. */
export type ComponentMetrics = {
  latencyMs: number;
  requestsPerMinute: number;
  errorRate: number;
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
  metrics?: ComponentMetrics;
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
