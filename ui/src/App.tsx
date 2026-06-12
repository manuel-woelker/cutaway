import { Match, Switch, createResource } from "solid-js";

import { fetchComponentInventory } from "./api/componentInventoryClient";
import { InventoryStatePanel } from "./components/InventoryStatePanel";
import { InventoryWorkspace } from "./components/InventoryWorkspace";
import { WorkspaceHeader } from "./components/WorkspaceHeader";

function App() {
  const [inventory] = createResource(fetchComponentInventory);

  return (
    <main class="app-shell">
      <section class="workspace" aria-label="Component graph workspace">
        <WorkspaceHeader inventory={inventory()} />

        <Switch>
          <Match when={inventory.loading}>
            <InventoryStatePanel
              title="Loading inventory"
              message="Waiting for the Cutaway service response."
            />
          </Match>
          <Match when={inventory.error}>
            {(error) => (
              <InventoryStatePanel
                title="Inventory unavailable"
                message={String(error().message ?? error())}
                tone="error"
              />
            )}
          </Match>
          <Match when={inventory()}>
            {(loadedInventory) => <InventoryWorkspace inventory={loadedInventory()} />}
          </Match>
        </Switch>
      </section>
    </main>
  );
}

export default App;
