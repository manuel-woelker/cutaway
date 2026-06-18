import { render, screen, waitFor } from "@solidjs/testing-library";
import { afterEach, describe, expect, it, vi } from "vitest";

import { componentWithMetrics, componentWithTasks, inventory } from "../test/fixtures";
import { InventoryWorkspace } from "./InventoryWorkspace";

describe("InventoryWorkspace", () => {
  afterEach(() => {
    window.location.hash = "";
    vi.restoreAllMocks();
  });

  it("selects the first component when the hash does not contain a valid selection", () => {
    window.location.hash = "#state=selectedComponent%3Dmissing";

    render(() => <InventoryWorkspace inventory={inventory()} />);

    expect(screen.getByRole("heading", { name: "API Gateway" })).toBeInTheDocument();
  });

  it("selects the component from the hash when it exists", () => {
    const state = new URLSearchParams({ selectedComponent: "component-catalog" });
    window.location.hash = new URLSearchParams({ state: state.toString() }).toString();

    render(() => <InventoryWorkspace inventory={inventory()} />);

    expect(screen.getByRole("heading", { name: "Component Catalog" })).toBeInTheDocument();
  });

  it("updates selection when the hash changes", () => {
    render(() => <InventoryWorkspace inventory={inventory()} />);

    const state = new URLSearchParams({ selectedComponent: "component-catalog" });
    window.location.hash = new URLSearchParams({ state: state.toString() }).toString();
    window.dispatchEvent(new HashChangeEvent("hashchange"));

    expect(screen.getByRole("heading", { name: "Component Catalog" })).toBeInTheDocument();
  });

  it("loads metric values on demand for the selected component", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch").mockResolvedValue({
      json: async () => ({
        error: null,
        data: {
          generatedAt: 1760000000000,
          values: [
            {
              metricId: "api-gateway.latency",
              componentId: "api-gateway",
              value: 18,
              updatedAt: 1760000000000,
            },
          ],
        },
      }),
    } as Response);

    render(() =>
      <InventoryWorkspace
        inventory={inventory({
          components: [
            componentWithMetrics(),
          ],
          dependencies: [],
        })}
      />,
    );

    await waitFor(() => expect(screen.getByText("18")).toBeInTheDocument());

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

  it("loads task executions on demand for the selected component", async () => {
    const fetchMock = vi.spyOn(globalThis, "fetch").mockResolvedValue({
      json: async () => ({
        error: null,
        data: {
          generatedAt: 1760000000000,
          executions: [
            {
              id: "exec-1",
              taskId: "api-gateway.http.request",
              componentId: "api-gateway",
              startedAt: 1760000000000,
              outcome: "success",
            },
          ],
        },
      }),
    } as Response);

    render(() =>
      <InventoryWorkspace
        inventory={inventory({
          components: [componentWithTasks()],
          dependencies: [],
        })}
      />,
    );

    await waitFor(() => expect(screen.getByText("success")).toBeInTheDocument());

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
});
