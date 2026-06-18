import { Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";

import { fetchMetricValues, fetchTaskExecutions } from "../api/componentInventoryClient";
import { buildComponentGraph } from "../graph/componentGraphModel";
import {
  onHashUiStateChange,
  parseHashUiState,
  writeSelectedComponentToHash,
} from "../state/hashUiState";
import type { ComponentInventory, MetricSample, TaskExecution } from "../types/componentInventory";
import { ComponentDetails } from "./ComponentDetails";
import { ComponentGraph } from "./ComponentGraph";

type InventoryWorkspaceProps = {
  inventory: ComponentInventory;
};

/** Coordinates inventory-specific state and delegates rendering to focused UI components. */
export function InventoryWorkspace(props: InventoryWorkspaceProps) {
  const [selectedId, setSelectedId] = createSignal<string>();
  const [metricValues, setMetricValues] = createSignal<MetricSample[]>([]);
  const [metricsLoading, setMetricsLoading] = createSignal(false);
  const [metricsError, setMetricsError] = createSignal<string>();
  const [taskExecutions, setTaskExecutions] = createSignal<TaskExecution[]>([]);
  const [tasksLoading, setTasksLoading] = createSignal(false);
  const [tasksError, setTasksError] = createSignal<string>();

  const graph = createMemo(() =>
    buildComponentGraph(props.inventory.components, props.inventory.dependencies),
  );

  const selectFromHashState = (selectedComponent: string | undefined) => {
    const nodes = graph().nodes;

    if (nodes.length === 0) {
      setSelectedId(undefined);
      return;
    }

    if (selectedComponent && nodes.some((node) => node.id === selectedComponent)) {
      setSelectedId(selectedComponent);
      return;
    }

    setSelectedId(nodes[0].id);
  };

  onMount(() => {
    selectFromHashState(parseHashUiState(window.location.hash).selectedComponent);

    const unsubscribe = onHashUiStateChange((state) => {
      selectFromHashState(state.selectedComponent);
    });

    onCleanup(unsubscribe);
  });

  createEffect(() => {
    selectFromHashState(parseHashUiState(window.location.hash).selectedComponent);
  });

  const selectedComponent = createMemo(() => {
    const nodes = graph().nodes;
    return nodes.find((component) => component.id === selectedId()) ?? nodes[0];
  });

  const refreshMetrics = async () => {
    const component = selectedComponent();

    if (!component?.metrics?.length) {
      setMetricValues([]);
      setMetricsError(undefined);
      setMetricsLoading(false);
      return;
    }

    const componentId = component.id;
    setMetricsLoading(true);
    setMetricsError(undefined);

    try {
      const snapshot = await fetchMetricValues({ componentIds: [componentId] });

      if (selectedComponent()?.id === componentId) {
        setMetricValues(snapshot.values);
      }
    } catch (error) {
      if (selectedComponent()?.id === componentId) {
        setMetricValues([]);
        setMetricsError(error instanceof Error ? error.message : "Failed to load metrics");
      }
    } finally {
      if (selectedComponent()?.id === componentId) {
        setMetricsLoading(false);
      }
    }
  };

  const refreshTasks = async () => {
    const component = selectedComponent();

    if (!component?.tasks?.length) {
      setTaskExecutions([]);
      setTasksError(undefined);
      setTasksLoading(false);
      return;
    }

    const componentId = component.id;
    setTasksLoading(true);
    setTasksError(undefined);

    try {
      const snapshot = await fetchTaskExecutions({ componentIds: [componentId], limit: 10 });

      if (selectedComponent()?.id === componentId) {
        setTaskExecutions(snapshot.executions);
      }
    } catch (error) {
      if (selectedComponent()?.id === componentId) {
        setTaskExecutions([]);
        setTasksError(error instanceof Error ? error.message : "Failed to load task executions");
      }
    } finally {
      if (selectedComponent()?.id === componentId) {
        setTasksLoading(false);
      }
    }
  };

  createEffect(() => {
    selectedComponent()?.id;
    void refreshMetrics();
    void refreshTasks();
  });

  return (
    <div class="content-grid">
      <ComponentGraph
        graph={graph()}
        selectedId={selectedId()}
        onSelect={writeSelectedComponentToHash}
      />

      <Show when={selectedComponent()}>
        {(component) => (
          <ComponentDetails
            component={component()}
            metricValues={metricValues()}
            metricsLoading={metricsLoading()}
            metricsError={metricsError()}
            onRefreshMetrics={refreshMetrics}
            taskExecutions={taskExecutions()}
            tasksLoading={tasksLoading()}
            tasksError={tasksError()}
            onRefreshTasks={refreshTasks}
          />
        )}
      </Show>
    </div>
  );
}
