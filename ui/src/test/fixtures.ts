import type {
  ComponentInventory,
  ComponentStatus,
  InventoryComponent,
  InventoryDependency,
} from "../types/componentInventory";

export function component(overrides: Partial<InventoryComponent> = {}): InventoryComponent {
  return {
    id: "api-gateway",
    name: "API Gateway",
    status: "healthy",
    description: "Routes traffic into the system.",
    tags: ["edge"],
    ...overrides,
  };
}

export function dependency(overrides: Partial<InventoryDependency> = {}): InventoryDependency {
  return {
    from: "api-gateway",
    to: "component-catalog",
    label: "queries",
    ...overrides,
  };
}

export function inventory(overrides: Partial<ComponentInventory> = {}): ComponentInventory {
  return {
    inventoryId: "inv_test",
    generatedAt: "2026-06-14T10:00:00Z",
    environment: "test",
    components: [
      component(),
      component({
        id: "component-catalog",
        name: "Component Catalog",
        status: "busy",
        layoutHints: { level: 1 },
      }),
    ],
    dependencies: [dependency()],
    ...overrides,
  };
}

export function statusComponent(status: ComponentStatus): InventoryComponent {
  return component({
    id: `component-${status}`,
    name: `${status} component`,
    status,
  });
}
