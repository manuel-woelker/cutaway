import type { ApiResponse, ComponentInventory } from "../types/componentInventory";

/** Fetches the current component inventory through the Cutaway HTTP API. */
export async function fetchComponentInventory(): Promise<ComponentInventory> {
  const response = await fetch("/cutaway", {
    method: "POST",
    headers: {
      "content-type": "application/json",
    },
    body: JSON.stringify({
      type: "getComponentInventory",
      environment: "local",
      includeMetrics: true,
      includeConfiguration: true,
    }),
  });

  const payload = (await response.json()) as ApiResponse<ComponentInventory>;

  if (payload.error) {
    throw new Error(payload.error.message);
  }

  if (!payload.data) {
    throw new Error("Inventory response did not include data");
  }

  return payload.data;
}
