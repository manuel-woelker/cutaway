import type { InventoryComponent, InventoryDependency } from "../types/componentInventory";

export const minGraphWidth = 1040;
export const minGraphHeight = 560;
export const nodeWidth = 190;
export const nodeHeight = 76;

const graphPaddingX = 60;
const graphPaddingY = 60;
const gridColumnWidth = 250;
const gridRowHeight = 130;

/** Component node with grid coordinates and SVG coordinates for rendering. */
export type GraphNode = InventoryComponent & {
  column: number;
  row: number;
  x: number;
  y: number;
};

/** Dependency edge with resolved source and target nodes. */
export type GraphEdge = InventoryDependency & {
  source: GraphNode;
  target: GraphNode;
};

/** Complete render model for the component graph. */
export type ComponentGraphModel = {
  nodes: GraphNode[];
  edges: GraphEdge[];
  width: number;
  height: number;
};

/** Builds a grid-based DAG render model from inventory components and dependencies. */
export function buildComponentGraph(
  components: InventoryComponent[],
  dependencies: InventoryDependency[],
): ComponentGraphModel {
  const nodes = layoutComponents(components, dependencies);
  const edges = resolveGraphEdges(dependencies, nodes);
  const { width, height } = graphDimensions(nodes);

  return { nodes, edges, width, height };
}

function layoutComponents(
  components: InventoryComponent[],
  dependencies: InventoryDependency[],
): GraphNode[] {
  const componentOrder = new Map(components.map((component, index) => [component.id, index]));
  const columnById = assignColumns(components, dependencies);
  const rowById = assignRows(components, columnById);

  return components
    .map((component) => {
      const column = columnById.get(component.id) ?? 0;
      const row = rowById.get(component.id) ?? 0;

      return {
        ...component,
        column,
        row,
        x: graphPaddingX + column * gridColumnWidth,
        y: graphPaddingY + row * gridRowHeight,
      };
    })
    .sort((left, right) => {
      const leftOrder = componentOrder.get(left.id) ?? Number.MAX_SAFE_INTEGER;
      const rightOrder = componentOrder.get(right.id) ?? Number.MAX_SAFE_INTEGER;
      return leftOrder - rightOrder;
    });
}

function assignColumns(
  components: InventoryComponent[],
  dependencies: InventoryDependency[],
): Map<string, number> {
  const componentIds = new Set(components.map((component) => component.id));
  const columnById = new Map(
    components.map((component) => [component.id, Math.max(0, component.layoutHints?.level ?? 0)]),
  );
  const validDependencies = dependencies.filter(
    (dependency) => componentIds.has(dependency.from) && componentIds.has(dependency.to),
  );

  for (let pass = 0; pass < components.length; pass += 1) {
    let changed = false;

    for (const dependency of validDependencies) {
      const sourceColumn = columnById.get(dependency.from) ?? 0;
      const targetColumn = columnById.get(dependency.to) ?? 0;
      const requiredTargetColumn = sourceColumn + 1;

      if (targetColumn < requiredTargetColumn) {
        columnById.set(dependency.to, requiredTargetColumn);
        changed = true;
      }
    }

    if (!changed) {
      break;
    }
  }

  return columnById;
}

function assignRows(
  components: InventoryComponent[],
  columnById: Map<string, number>,
): Map<string, number> {
  const rowById = new Map<string, number>();
  const nextRowByColumn = new Map<number, number>();

  for (const component of components) {
    const column = columnById.get(component.id) ?? 0;
    const row = nextRowByColumn.get(column) ?? 0;

    rowById.set(component.id, row);
    nextRowByColumn.set(column, row + 1);
  }

  return rowById;
}

function resolveGraphEdges(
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

function graphDimensions(nodes: GraphNode[]): { width: number; height: number } {
  const maxColumn = Math.max(0, ...nodes.map((node) => node.column));
  const maxRow = Math.max(0, ...nodes.map((node) => node.row));

  return {
    width: Math.max(minGraphWidth, graphPaddingX * 2 + maxColumn * gridColumnWidth + nodeWidth),
    height: Math.max(minGraphHeight, graphPaddingY * 2 + maxRow * gridRowHeight + nodeHeight),
  };
}
