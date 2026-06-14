import { For, Show, createMemo } from "solid-js";

import type { GraphNode } from "../graph/componentGraphModel";
import { statusLabels } from "./statusLabels";

type ComponentDetailsProps = {
  component: GraphNode;
};

/** Detail panel for the currently selected component. */
export function ComponentDetails(props: ComponentDetailsProps) {
  const configurationEntries = createMemo(() =>
    Object.entries(props.component.configuration ?? {}).sort(([left], [right]) =>
      left.localeCompare(right),
    ),
  );

  return (
    <aside class="details-panel" aria-label="Selected component details">
      <div class="status-row">
        <span class={`status-dot ${props.component.status}`} />
        <span>{statusLabels[props.component.status]}</span>
      </div>
      <h2>{props.component.name}</h2>
      <p>{props.component.description ?? "No description available."}</p>

      <dl class="metrics">
        <Show when={props.component.metrics}>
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
      </dl>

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
