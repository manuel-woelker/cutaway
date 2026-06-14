import { For } from "solid-js";

import {
  type ComponentGraphModel,
  type GraphNode,
  nodeHeight,
  nodeWidth,
} from "../graph/componentGraphModel";
import { statusLabels } from "./statusLabels";

type ComponentGraphProps = {
  graph: ComponentGraphModel;
  selectedId?: string;
  onSelect: (componentId: string) => void;
};

type NodeKeyConfiguration = {
  key: string;
  value: string;
};

const maxNodeKeyConfigurations = 2;

/** SVG graph renderer for the inventory view. */
export function ComponentGraph(props: ComponentGraphProps) {
  return (
    <section class="graph-panel" aria-label="System component graph">
      <svg
        class="graph"
        viewBox={`0 0 ${props.graph.width} ${props.graph.height}`}
        role="img"
        aria-labelledby="graph-title"
      >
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

        <For each={props.graph.edges}>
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

        <For each={props.graph.nodes}>
          {(component) => (
            <g
              classList={{
                node: true,
                selected: props.selectedId === component.id,
                [component.status]: true,
              }}
              role="button"
              tabindex="0"
              aria-label={`${component.name}, ${statusLabels[component.status]}`}
              transform={`translate(${component.x} ${component.y})`}
              onClick={() => props.onSelect(component.id)}
              onKeyDown={(event) => {
                if (event.key === "Enter" || event.key === " ") {
                  event.preventDefault();
                  props.onSelect(component.id);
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
              <For each={nodeKeyConfiguration(component)}>
                {(configuration, index) => (
                  <text class="node-config" x="18" y={75 + index() * 15}>
                    {configuration.key}: {configuration.value}
                  </text>
                )}
              </For>
            </g>
          )}
        </For>
      </svg>
    </section>
  );
}

function nodeKeyConfiguration(component: GraphNode): NodeKeyConfiguration[] {
  return Object.entries(component.keyConfiguration ?? {})
    .sort(([left], [right]) => left.localeCompare(right))
    .slice(0, maxNodeKeyConfigurations)
    .map(([key, value]) => ({
      key,
      value: truncateNodeText(value),
    }));
}

function truncateNodeText(value: string): string {
  const maxLength = 24;

  if (value.length <= maxLength) {
    return value;
  }

  return `${value.slice(0, maxLength - 1)}...`;
}
