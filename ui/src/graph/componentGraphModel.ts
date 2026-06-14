import type { InventoryComponent, InventoryDependency } from "../types/componentInventory";

export const minGraphWidth = 1040;
export const minGraphHeight = 560;
export const minNodeWidth = 190;
export const nodeHeight = 96;
export const maxNodeKeyConfigurations = 2;

const graphPaddingX = 60;
const graphPaddingY = 60;
const gridColumnGap = 60;
const gridRowHeight = 150;
const nodePaddingRight = 18;
const nodeTitleX = 42;
const nodeTextX = 18;
const nodeTitleFont = "750 15px Inter, ui-sans-serif, system-ui, sans-serif";
const nodeMetaFont = "650 13px Inter, ui-sans-serif, system-ui, sans-serif";
const nodeConfigFont = "750 11px Inter, ui-sans-serif, system-ui, sans-serif";
const edgeLabelFont = "650 13px Inter, ui-sans-serif, system-ui, sans-serif";
const edgeLabelPaddingX = 44;

const componentStatusLabels = {
  healthy: "Healthy",
  degraded: "Degraded",
  busy: "Busy",
  unknown: "Unknown",
} satisfies Record<InventoryComponent["status"], string>;

/** Component node with grid coordinates and SVG coordinates for rendering. */
export type GraphNode = InventoryComponent & {
  column: number;
  row: number;
  x: number;
  y: number;
  width: number;
  height: number;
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

export type NodeKeyConfiguration = {
  key: string;
  value: string;
  label: string;
};

export function nodeKeyConfiguration(component: InventoryComponent): NodeKeyConfiguration[] {
  return Object.entries(component.keyConfiguration ?? {})
    .sort(([left], [right]) => left.localeCompare(right))
    .slice(0, maxNodeKeyConfigurations)
    .map(([key, value]) => ({
      key,
      value,
      label: `${key}: ${value}`,
    }));
}

function layoutComponents(
  components: InventoryComponent[],
  dependencies: InventoryDependency[],
): GraphNode[] {
  const componentOrder = new Map(components.map((component, index) => [component.id, index]));
  const columnById = assignColumns(components, dependencies);
  const rowById = assignRows(components, columnById);
  const widthById = measureNodeWidths(components);
  const xByColumn = assignColumnPositions(components, dependencies, columnById, widthById);

  return components
    .map((component) => {
      const column = columnById.get(component.id) ?? 0;
      const row = rowById.get(component.id) ?? 0;
      const width = widthById.get(component.id) ?? minNodeWidth;

      return {
        ...component,
        column,
        row,
        x: xByColumn.get(column) ?? graphPaddingX,
        y: graphPaddingY + row * gridRowHeight,
        width,
        height: nodeHeight,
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

function measureNodeWidths(components: InventoryComponent[]): Map<string, number> {
  const measureText = createTextMeasurer();
  const widthById = new Map<string, number>();

  for (const component of components) {
    const titleWidth = nodeTitleX + measureText(component.name, nodeTitleFont) + nodePaddingRight;
    const statusWidth =
      nodeTextX + measureText(componentStatusLabels[component.status], nodeMetaFont) + nodePaddingRight;
    const configurationWidth = Math.max(
      0,
      ...nodeKeyConfiguration(component).map(
        (configuration) =>
          nodeTextX + measureText(configuration.label, nodeConfigFont) + nodePaddingRight,
      ),
    );

    widthById.set(
      component.id,
      Math.ceil(Math.max(minNodeWidth, titleWidth, statusWidth, configurationWidth)),
    );
  }

  return widthById;
}

function assignColumnPositions(
  components: InventoryComponent[],
  dependencies: InventoryDependency[],
  columnById: Map<string, number>,
  widthById: Map<string, number>,
): Map<number, number> {
  const widthByColumn = new Map<number, number>();
  const gapAfterColumn = measureEdgeGaps(dependencies, columnById);

  for (const component of components) {
    const column = columnById.get(component.id) ?? 0;
    const width = widthById.get(component.id) ?? minNodeWidth;
    const columnWidth = widthByColumn.get(column) ?? minNodeWidth;

    widthByColumn.set(column, Math.max(columnWidth, width));
  }

  const xByColumn = new Map<number, number>();
  const maxColumn = Math.max(0, ...widthByColumn.keys());
  let x = graphPaddingX;

  for (let column = 0; column <= maxColumn; column += 1) {
    xByColumn.set(column, x);
    x += (widthByColumn.get(column) ?? minNodeWidth) + (gapAfterColumn.get(column) ?? gridColumnGap);
  }

  return xByColumn;
}

function measureEdgeGaps(
  dependencies: InventoryDependency[],
  columnById: Map<string, number>,
): Map<number, number> {
  const measureText = createTextMeasurer();
  const gapAfterColumn = new Map<number, number>();

  for (const dependency of dependencies) {
    const sourceColumn = columnById.get(dependency.from);
    const targetColumn = columnById.get(dependency.to);

    if (sourceColumn === undefined || targetColumn === undefined) {
      continue;
    }

    if (targetColumn !== sourceColumn + 1) {
      continue;
    }

    const label = dependency.label ?? "depends on";
    const requiredGap = Math.ceil(measureText(label, edgeLabelFont) + edgeLabelPaddingX);
    const currentGap = gapAfterColumn.get(sourceColumn) ?? gridColumnGap;

    gapAfterColumn.set(sourceColumn, Math.max(currentGap, requiredGap));
  }

  return gapAfterColumn;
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
  const maxNodeRight = Math.max(0, ...nodes.map((node) => node.x + node.width));
  const maxRow = Math.max(0, ...nodes.map((node) => node.row));

  return {
    width: Math.max(minGraphWidth, maxNodeRight + graphPaddingX),
    height: Math.max(minGraphHeight, graphPaddingY * 2 + maxRow * gridRowHeight + nodeHeight),
  };
}

function createTextMeasurer(): (text: string, font: string) => number {
  if (typeof document === "undefined") {
    return approximateTextWidth;
  }

  const canvas = document.createElement("canvas");
  const context = canvas.getContext("2d");

  if (!context) {
    return approximateTextWidth;
  }

  return (text, font) => {
    context.font = font;
    return context.measureText(text).width;
  };
}

function approximateTextWidth(text: string, font: string): number {
  const fontSize = Number(font.match(/(\d+)px/)?.[1] ?? 13);

  return text.length * fontSize * 0.58;
}
