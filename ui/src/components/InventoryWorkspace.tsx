import { Show, createEffect, createMemo, createSignal } from "solid-js";

import { layoutComponents, resolveGraphEdges } from "../graph/componentGraphModel";
import type { ComponentInventory } from "../types/componentInventory";
import { ComponentDetails } from "./ComponentDetails";
import { ComponentGraph } from "./ComponentGraph";

type InventoryWorkspaceProps = {
  inventory: ComponentInventory;
};

/** Coordinates inventory-specific state and delegates rendering to focused UI components. */
export function InventoryWorkspace(props: InventoryWorkspaceProps) {
  const [selectedId, setSelectedId] = createSignal<string>();

  const graphNodes = createMemo(() => layoutComponents(props.inventory.components));
  const graphEdges = createMemo(() => resolveGraphEdges(props.inventory.dependencies, graphNodes()));

  createEffect(() => {
    const nodes = graphNodes();
    const currentSelection = selectedId();

    if (nodes.length > 0 && !nodes.some((node) => node.id === currentSelection)) {
      setSelectedId(nodes[0].id);
    }
  });

  const selectedComponent = createMemo(() => {
    const nodes = graphNodes();
    return nodes.find((component) => component.id === selectedId()) ?? nodes[0];
  });

  return (
    <div class="content-grid">
      <ComponentGraph
        nodes={graphNodes()}
        edges={graphEdges()}
        selectedId={selectedId()}
        onSelect={setSelectedId}
      />

      <Show when={selectedComponent()}>
        {(component) => <ComponentDetails component={component()} generatedAt={props.inventory.generatedAt} />}
      </Show>
    </div>
  );
}
