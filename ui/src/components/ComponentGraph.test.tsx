import { render, screen, within } from "@solidjs/testing-library";
import { describe, expect, it, vi } from "vitest";

import { buildComponentGraph } from "../graph/componentGraphModel";
import { component, dependency } from "../test/fixtures";
import { ComponentGraph } from "./ComponentGraph";

describe("ComponentGraph", () => {
  it("renders nodes, key configuration, and centered edge labels", () => {
    const onSelect = vi.fn();
    const graph = buildComponentGraph(
      [
        component({
          id: "cutaway",
          name: "Cutaway",
          status: "healthy",
          keyConfiguration: { version: "0.1.0" },
        }),
        component({
          id: "cutaway-http-server",
          name: "Cutaway HTTP Server",
          status: "healthy",
          layoutHints: { level: 1 },
          keyConfiguration: { url: "http://127.0.0.1:3000/cutaway" },
        }),
      ],
      [dependency({ from: "cutaway", to: "cutaway-http-server", label: "serves UI and API" })],
    );

    render(() => <ComponentGraph graph={graph} onSelect={onSelect} selectedId="cutaway" />);

    const cutawayNode = screen.getByRole("button", { name: "Cutaway, Healthy" });
    const edgeLabel = screen.getByText("serves UI and API");

    expect(cutawayNode).toBeInTheDocument();
    expect(screen.getByText("version: 0.1.0")).toBeInTheDocument();
    expect(screen.getByText("url: http://127.0.0.1:3000/cutaway")).toBeInTheDocument();
    expect(edgeLabel).toHaveAttribute("text-anchor", "middle");
    expect(edgeLabel).toHaveAttribute("dominant-baseline", "middle");
    expect(within(cutawayNode).queryByText("Healthy")).not.toBeInTheDocument();
  });

  it("selects nodes by click and keyboard", () => {
    const onSelect = vi.fn();
    const graph = buildComponentGraph([component()], []);

    render(() => <ComponentGraph graph={graph} onSelect={onSelect} />);

    const node = screen.getByRole("button", { name: "API Gateway, Healthy" });
    node.dispatchEvent(new MouseEvent("click", { bubbles: true }));
    node.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }));

    expect(onSelect).toHaveBeenCalledWith("api-gateway");
    expect(onSelect).toHaveBeenCalledTimes(2);
  });
});
