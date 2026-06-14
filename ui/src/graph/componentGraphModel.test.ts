import { afterEach, describe, expect, it, vi } from "vitest";

import { component, dependency } from "../test/fixtures";
import { buildComponentGraph, minNodeWidth } from "./componentGraphModel";

describe("buildComponentGraph", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("uses hierarchy hints and dependencies to assign columns", () => {
    const graph = buildComponentGraph(
      [
        component({ id: "root", name: "Root", layoutHints: { level: 0 } }),
        component({ id: "worker", name: "Worker", layoutHints: { level: 0 } }),
        component({ id: "store", name: "Store" }),
      ],
      [
        dependency({ from: "root", to: "worker" }),
        dependency({ from: "worker", to: "store" }),
      ],
    );

    expect(graph.nodes.find((node) => node.id === "root")?.column).toBe(0);
    expect(graph.nodes.find((node) => node.id === "worker")?.column).toBe(1);
    expect(graph.nodes.find((node) => node.id === "store")?.column).toBe(2);
  });

  it("sizes nodes from visible title and key configuration text", () => {
    mockTextMeasurement((text) => text.length * 10);

    const graph = buildComponentGraph(
      [
        component({
          id: "cutaway-http-server",
          name: "HTTP",
          keyConfiguration: {
            url: "http://127.0.0.1:3000/cutaway",
          },
        }),
      ],
      [],
    );

    expect(graph.nodes[0].width).toBeGreaterThan(minNodeWidth);
  });

  it("expands adjacent column gaps for long edge labels", () => {
    mockTextMeasurement((text) => text.length * 12);

    const graph = buildComponentGraph(
      [
        component({ id: "source", name: "Source", layoutHints: { level: 0 } }),
        component({ id: "target", name: "Target", layoutHints: { level: 1 } }),
      ],
      [
        dependency({
          from: "source",
          to: "target",
          label: "publishes a very detailed inventory event",
        }),
      ],
    );

    const source = graph.nodes.find((node) => node.id === "source");
    const target = graph.nodes.find((node) => node.id === "target");

    expect(source).toBeDefined();
    expect(target).toBeDefined();
    expect(target!.x - (source!.x + source!.width)).toBeGreaterThan(300);
  });

  it("resolves only dependencies whose endpoints exist", () => {
    const graph = buildComponentGraph(
      [component({ id: "source" }), component({ id: "target" })],
      [
        dependency({ from: "source", to: "target" }),
        dependency({ from: "source", to: "missing" }),
      ],
    );

    expect(graph.edges).toHaveLength(1);
    expect(graph.edges[0].target.id).toBe("target");
  });
});

function mockTextMeasurement(measure: (text: string) => number): void {
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue({
    font: "",
    measureText: (text: string) => ({ width: measure(text) }),
  } as CanvasRenderingContext2D);
}
