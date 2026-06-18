import type {
  ApiResponse,
  ComponentInventory,
  MetricSnapshot,
  TaskExecutionOutcome,
  TaskExecutionSnapshot,
} from "../types/componentInventory";

/** Fetches the current component inventory through the Cutaway HTTP API. */
export async function fetchComponentInventory(): Promise<ComponentInventory> {
  const response = await fetch("/cutaway", {
    method: "POST",
    headers: {
      "content-type": "application/json",
    },
    body: JSON.stringify({
      type: "getComponentInventory",
      environment: "local",
      includeMetrics: true,
      includeTasks: true,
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

type TaskExecutionFilters = {
  componentIds?: string[];
  taskIds?: string[];
  outcome?: TaskExecutionOutcome;
  limit?: number;
};

/** Fetches task executions through the Cutaway HTTP API. */
export async function fetchTaskExecutions(
  filters: TaskExecutionFilters = {},
): Promise<TaskExecutionSnapshot> {
  const response = await fetch("/cutaway", {
    method: "POST",
    headers: {
      "content-type": "application/json",
    },
    body: JSON.stringify({
      type: "getTaskExecutions",
      componentIds: filters.componentIds ?? [],
      taskIds: filters.taskIds ?? [],
      outcome: filters.outcome,
      limit: filters.limit,
    }),
  });

  const payload = (await response.json()) as ApiResponse<TaskExecutionSnapshot>;

  if (payload.error) {
    throw new Error(payload.error.message);
  }

  if (!payload.data) {
    throw new Error("Task executions response did not include data");
  }

  return payload.data;
}

type MetricValueFilters = {
  componentIds?: string[];
  metricIds?: string[];
};

/** Fetches current metric values through the Cutaway HTTP API. */
export async function fetchMetricValues(
  filters: MetricValueFilters = {},
): Promise<MetricSnapshot> {
  const response = await fetch("/cutaway", {
    method: "POST",
    headers: {
      "content-type": "application/json",
    },
    body: JSON.stringify({
      type: "getMetricValues",
      componentIds: filters.componentIds ?? [],
      metricIds: filters.metricIds ?? [],
    }),
  });

  const payload = (await response.json()) as ApiResponse<MetricSnapshot>;

  if (payload.error) {
    throw new Error(payload.error.message);
  }

  if (!payload.data) {
    throw new Error("Metric values response did not include data");
  }

  return payload.data;
}
