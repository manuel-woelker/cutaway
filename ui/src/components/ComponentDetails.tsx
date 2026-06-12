import { Show } from "solid-js";

import type { GraphNode } from "../graph/componentGraphModel";
import { statusLabels } from "./statusLabels";

type ComponentDetailsProps = {
  component: GraphNode;
  generatedAt: string;
};

/** Detail panel for the currently selected component. */
export function ComponentDetails(props: ComponentDetailsProps) {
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
        <div>
          <dt>Updated</dt>
          <dd>{props.generatedAt}</dd>
        </div>
      </dl>
    </aside>
  );
}
