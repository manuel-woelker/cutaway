import type { ComponentInventory } from "../types/componentInventory";

type WorkspaceHeaderProps = {
  inventory?: ComponentInventory;
};

/** Page header and high-level inventory summary. */
export function WorkspaceHeader(props: WorkspaceHeaderProps) {
  return (
    <header class="top-bar">
      <div>
        <p class="eyebrow">Cutaway</p>
        <h1>Component Graph</h1>
      </div>
      <div class="summary-strip" aria-label="System summary">
        <span>{props.inventory?.components.length ?? 0} components</span>
        <span>{props.inventory?.dependencies.length ?? 0} dependencies</span>
        <span>{props.inventory?.environment ?? "Loading"}</span>
      </div>
    </header>
  );
}
