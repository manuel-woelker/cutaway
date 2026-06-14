import { afterEach, describe, expect, it, vi } from "vitest";

import { inventory } from "../test/fixtures";
import { fetchComponentInventory } from "./componentInventoryClient";

describe("fetchComponentInventory", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("posts the inventory request and returns response data", async () => {
    const data = inventory();
    const fetchMock = mockFetch({
      error: null,
      data,
    });

    await expect(fetchComponentInventory()).resolves.toEqual(data);

    expect(fetchMock).toHaveBeenCalledWith("/cutaway", {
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
  });

  it("throws when the API response contains an error", async () => {
    mockFetch({
      error: {
        code: "invalid_request",
        message: "invalid request body",
      },
      data: null,
    });

    await expect(fetchComponentInventory()).rejects.toThrow("invalid request body");
  });

  it("throws when the API response has no data", async () => {
    mockFetch({
      error: null,
      data: null,
    });

    await expect(fetchComponentInventory()).rejects.toThrow(
      "Inventory response did not include data",
    );
  });
});

function mockFetch(payload: unknown) {
  return vi.spyOn(globalThis, "fetch").mockResolvedValue({
    json: async () => payload,
  } as Response);
}
