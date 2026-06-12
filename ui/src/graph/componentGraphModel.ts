import type { InventoryComponent, InventoryDependency } from "../types/componentInventory";

export const graphWidth = 1040;
export const graphHeight = 560;
export const nodeWidth = 190;
export const nodeHeight = 76;

/** Component node with coordinates for SVG rendering. */
export type GraphNode = InventoryComponent & {
  x: number;
  y: number;
};

/** Dependency edge with resolved source and target nodes. */
export type GraphEdge = InventoryDependency & {
  source: GraphNode;
  target: GraphNode;
};

/** Places components in a stable radial layout for the current prototype graph. */
export function layoutComponents(components: InventoryComponent[]): GraphNode[] {
  if (components.length === 0) {
    return [];
  }

  if (components.length === 1) {
    return [
      {
        ...components[0],
        x: graphWidth / 2 - nodeWidth / 2,
        y: graphHeight / 2 - nodeHeight / 2,
      },
    ];
  }

  const centerX = graphWidth / 2 - nodeWidth / 2;
  const centerY = graphHeight / 2 - nodeHeight / 2;
  const radiusX = 340;
  const radiusY = 175;

  return components.map((component, index) => {
    const angle = (index / components.length) * Math.PI * 2 - Math.PI / 2;

    return {
      ...component,
      x: Math.round(centerX + Math.cos(angle) * radiusX),
      y: Math.round(centerY + Math.sin(angle) * radiusY),
    };
  });
}

/** Resolves API dependency IDs into renderable graph edges. */
export function resolveGraphEdges(
  dependencies: InventoryDependency[],
  nodes: GraphNode[],
): GraphEdge[] {
  const nodeById = new Map(nodes.map((component) => [component.id, component]));

  return dependencies
    .map((dependency) => ({
      ...dependency,
      source: nodeById.get(dependency.from),
      target: nodeById.get(dependency.to),
    }))
    .filter((dependency): dependency is GraphEdge => Boolean(dependency.source && dependency.target));
}
