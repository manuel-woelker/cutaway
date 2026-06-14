import { render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";

import { component } from "../test/fixtures";
import type { GraphNode } from "../graph/componentGraphModel";
import { ComponentDetails } from "./ComponentDetails";

describe("ComponentDetails", () => {
  it("renders component summary and metrics", () => {
    render(() => (
      <ComponentDetails
        component={graphNode({
          metrics: {
            latencyMs: 42,
            requestsPerMinute: 1200,
            errorRate: 0.2,
          },
        })}
      />
    ));

    expect(screen.getByRole("complementary", { name: "Selected component details" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "API Gateway" })).toBeInTheDocument();
    expect(screen.getByText("42 ms")).toBeInTheDocument();
    expect(screen.getByText("1,200 rpm")).toBeInTheDocument();
    expect(screen.queryByText("Updated")).not.toBeInTheDocument();
  });

  it("renders configuration as compact key value rows", () => {
    render(() => (
      <ComponentDetails
        component={graphNode({
          configuration: {
            runtime: "container",
            region: "eu-central-1",
          },
        })}
      />
    ));

    expect(screen.getByRole("heading", { name: "Configuration" })).toBeInTheDocument();
    expect(screen.getByText("region")).toBeInTheDocument();
    expect(screen.getByText("eu-central-1")).toBeInTheDocument();
    expect(screen.getByText("runtime")).toBeInTheDocument();
    expect(screen.getByText("container")).toBeInTheDocument();
  });
});

function graphNode(overrides: Partial<GraphNode> = {}): GraphNode {
  return {
    ...component(),
    column: 0,
    row: 0,
    x: 0,
    y: 0,
    width: 220,
    height: 96,
    ...overrides,
  };
}
