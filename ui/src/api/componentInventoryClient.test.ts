import { afterEach, describe, expect, it, vi } from "vitest";

import { inventory } from "../test/fixtures";
import {
  fetchComponentInventory,
  fetchMetricValues,
  fetchTaskExecutions,
} from "./componentInventoryClient";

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
        includeTasks: true,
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

describe("fetchTaskExecutions", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("posts filtered task execution requests and returns response data", async () => {
    const data = {
      generatedAt: 1760000000000,
      executions: [
        {
          id: "exec-1",
          taskId: "api-gateway.http.request",
          componentId: "api-gateway",
          startedAt: 1760000000000,
          outcome: "success" as const,
        },
      ],
    };
    const fetchMock = mockFetch({
      error: null,
      data,
    });

    await expect(
      fetchTaskExecutions({ componentIds: ["api-gateway"], limit: 10 }),
    ).resolves.toEqual(data);

    expect(fetchMock).toHaveBeenCalledWith("/cutaway", {
      method: "POST",
      headers: {
        "content-type": "application/json",
      },
      body: JSON.stringify({
        type: "getTaskExecutions",
        componentIds: ["api-gateway"],
        taskIds: [],
        outcome: undefined,
        limit: 10,
      }),
    });
  });

  it("throws when task execution responses contain an error", async () => {
    mockFetch({
      error: {
        code: "invalid_request",
        message: "invalid task request",
      },
      data: null,
    });

    await expect(fetchTaskExecutions()).rejects.toThrow("invalid task request");
  });
});

describe("fetchMetricValues", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("posts filtered metric value requests and returns response data", async () => {
    const data = {
      generatedAt: 1760000000000,
      values: [
        {
          metricId: "api-gateway.latency",
          componentId: "api-gateway",
          value: 18,
          updatedAt: 1760000000000,
        },
      ],
    };
    const fetchMock = mockFetch({
      error: null,
      data,
    });

    await expect(fetchMetricValues({ componentIds: ["api-gateway"] })).resolves.toEqual(data);

    expect(fetchMock).toHaveBeenCalledWith("/cutaway", {
      method: "POST",
      headers: {
        "content-type": "application/json",
      },
      body: JSON.stringify({
        type: "getMetricValues",
        componentIds: ["api-gateway"],
        metricIds: [],
      }),
    });
  });

  it("throws when metric value responses contain an error", async () => {
    mockFetch({
      error: {
        code: "invalid_request",
        message: "invalid metric request",
      },
      data: null,
    });

    await expect(fetchMetricValues()).rejects.toThrow("invalid metric request");
  });
});

function mockFetch(payload: unknown) {
  return vi.spyOn(globalThis, "fetch").mockResolvedValue({
    json: async () => payload,
  } as Response);
}
