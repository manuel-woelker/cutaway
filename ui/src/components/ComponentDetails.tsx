import { For, Show, createMemo } from "solid-js";

import type { GraphNode } from "../graph/componentGraphModel";
import type { MetricSample, TaskExecution } from "../types/componentInventory";
import { statusLabels } from "./statusLabels";

type ComponentDetailsProps = {
  component: GraphNode;
  metricValues?: MetricSample[];
  metricsLoading?: boolean;
  metricsError?: string;
  onRefreshMetrics?: () => void;
  taskExecutions?: TaskExecution[];
  tasksLoading?: boolean;
  tasksError?: string;
  onRefreshTasks?: () => void;
};

/** Detail panel for the currently selected component. */
export function ComponentDetails(props: ComponentDetailsProps) {
  const configurationEntries = createMemo(() =>
    Object.entries(props.component.configuration ?? {}).sort(([left], [right]) =>
      left.localeCompare(right),
    ),
  );
  const metricEntries = createMemo(() => {
    const valuesByMetricId = new Map(
      (props.metricValues ?? []).map((sample) => [sample.metricId, sample]),
    );

    return (props.component.metrics ?? []).map((metric) => ({
      definition: metric,
      sample: valuesByMetricId.get(metric.id),
    }));
  });
  const taskEntries = createMemo(() => props.component.tasks ?? []);
  const executionEntries = createMemo(() => props.taskExecutions ?? []);

  return (
    <aside class="details-panel" aria-label="Selected component details">
      <div class="status-row">
        <span class={`status-dot ${props.component.status}`} />
        <span>{statusLabels[props.component.status]}</span>
      </div>
      <h2>{props.component.name}</h2>
      <p>{props.component.description ?? "No description available."}</p>

      <Show when={metricEntries().length > 0}>
        <section class="metric-values" aria-label="Component metrics">
          <div class="section-heading-row">
            <h3>Metrics</h3>
            <button type="button" onClick={props.onRefreshMetrics} disabled={props.metricsLoading}>
              Refresh
            </button>
          </div>
          <Show when={props.metricsError}>
            {(error) => <p class="inline-error">{error()}</p>}
          </Show>
          <dl>
            <For each={metricEntries()}>
              {({ definition, sample }) => (
                <div>
                  <dt>
                    <span>{definition.label}</span>
                    <small>{definition.description}</small>
                  </dt>
                  <dd>
                    <Show when={sample} fallback="No value">
                      {(value) => (
                        <>
                          <strong>{formatMetricValue(value().value)}</strong>
                          <span>{definition.unit}</span>
                        </>
                      )}
                    </Show>
                  </dd>
                </div>
              )}
            </For>
          </dl>
        </section>
      </Show>

      <Show when={taskEntries().length > 0}>
        <section class="task-definitions" aria-label="Component tasks">
          <div class="section-heading-row">
            <h3>Tasks</h3>
            <button type="button" onClick={props.onRefreshTasks} disabled={props.tasksLoading}>
              Refresh
            </button>
          </div>
          <Show when={props.tasksError}>
            {(error) => <p class="inline-error">{error()}</p>}
          </Show>
          <dl>
            <For each={taskEntries()}>
              {(task) => (
                <div>
                  <dt>{task.label}</dt>
                  <dd>{task.description}</dd>
                </div>
              )}
            </For>
          </dl>
        </section>
      </Show>

      <Show when={executionEntries().length > 0}>
        <section class="task-executions" aria-label="Task executions">
          <h3>Executions</h3>
          <For each={executionEntries()}>
            {(execution) => (
              <article>
                <div class="execution-summary">
                  <strong>{taskLabel(props.component, execution.taskId)}</strong>
                  <span>{execution.outcome ?? "running"}</span>
                </div>
                <Show when={Object.entries(execution.parameters ?? {}).length > 0}>
                  <dl class="execution-fields">
                    <For each={Object.entries(execution.parameters ?? {})}>
                      {([key, value]) => (
                        <div>
                          <dt>{key}</dt>
                          <dd>{value}</dd>
                        </div>
                      )}
                    </For>
                  </dl>
                </Show>
                <ol>
                  <For each={execution.events ?? []}>
                    {(event) => (
                      <li>
                        <span>{event.eventType}</span>
                        <Show when={event.message}>
                          {(message) => <p>{message()}</p>}
                        </Show>
                      </li>
                    )}
                  </For>
                </ol>
                <Show when={Object.entries(execution.result ?? {}).length > 0}>
                  <dl class="execution-fields">
                    <For each={Object.entries(execution.result ?? {})}>
                      {([key, value]) => (
                        <div>
                          <dt>{key}</dt>
                          <dd>{value}</dd>
                        </div>
                      )}
                    </For>
                  </dl>
                </Show>
              </article>
            )}
          </For>
        </section>
      </Show>

      <Show when={configurationEntries().length > 0}>
        <section class="configuration" aria-label="Component configuration">
          <h3>Configuration</h3>
          <dl>
            <For each={configurationEntries()}>
              {([key, value]) => (
                <div>
                  <dt>{key}</dt>
                  <dd>{value}</dd>
                </div>
              )}
            </For>
          </dl>
        </section>
      </Show>
    </aside>
  );
}

function formatMetricValue(value: number): string {
  return Number.isInteger(value)
    ? value.toLocaleString()
    : value.toLocaleString(undefined, { maximumFractionDigits: 2 });
}

function taskLabel(component: GraphNode, taskId: string): string {
  return component.tasks?.find((task) => task.id === taskId)?.label ?? taskId;
}
