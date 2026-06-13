import { Show, createEffect, createMemo, createSignal, onCleanup, onMount } from "solid-js";

import { buildComponentGraph } from "../graph/componentGraphModel";
import {
  onHashUiStateChange,
  parseHashUiState,
  writeSelectedComponentToHash,
} from "../state/hashUiState";
import type { ComponentInventory } from "../types/componentInventory";
import { ComponentDetails } from "./ComponentDetails";
import { ComponentGraph } from "./ComponentGraph";

type InventoryWorkspaceProps = {
  inventory: ComponentInventory;
};

/** Coordinates inventory-specific state and delegates rendering to focused UI components. */
export function InventoryWorkspace(props: InventoryWorkspaceProps) {
  const [selectedId, setSelectedId] = createSignal<string>();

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

  return (
    <div class="content-grid">
      <ComponentGraph
        graph={graph()}
        selectedId={selectedId()}
        onSelect={writeSelectedComponentToHash}
      />

      <Show when={selectedComponent()}>
        {(component) => <ComponentDetails component={component()} generatedAt={props.inventory.generatedAt} />}
      </Show>
    </div>
  );
}
