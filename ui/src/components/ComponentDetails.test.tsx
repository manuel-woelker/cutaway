import { render, screen } from "@solidjs/testing-library";
import { describe, expect, it } from "vitest";

import { component, componentWithMetrics, componentWithTasks } from "../test/fixtures";
import type { GraphNode } from "../graph/componentGraphModel";
import { ComponentDetails } from "./ComponentDetails";

describe("ComponentDetails", () => {
  it("renders component summary and metric values", () => {
    render(() => (
      <ComponentDetails
        component={graphNode(componentWithMetrics())}
        metricValues={[
          {
            metricId: "api-gateway.latency",
            componentId: "api-gateway",
            value: 42,
            updatedAt: 1760000000000,
          },
          {
            metricId: "api-gateway.requests",
            componentId: "api-gateway",
            value: 1200,
            updatedAt: 1760000000000,
          },
        ]}
      />
    ));

    expect(screen.getByRole("complementary", { name: "Selected component details" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "API Gateway" })).toBeInTheDocument();
    expect(screen.getByRole("heading", { name: "Metrics" })).toBeInTheDocument();
    expect(screen.getByText("42")).toBeInTheDocument();
    expect(screen.getByText("ms")).toBeInTheDocument();
    expect(screen.getByText("1,200")).toBeInTheDocument();
    expect(screen.getByText("rpm")).toBeInTheDocument();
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

  it("renders task definitions and executions", () => {
    render(() => (
      <ComponentDetails
        component={graphNode(componentWithTasks())}
        taskExecutions={[
          {
            id: "exec-1",
            taskId: "api-gateway.http.request",
            componentId: "api-gateway",
            startedAt: 1760000000000,
            outcome: "success",
            parameters: {
              method: "GET",
            },
            events: [
              {
                timestamp: 1760000000000,
                eventType: "started",
              },
              {
                timestamp: 1760000000001,
                eventType: "message",
                message: "Routing request to component catalog.",
              },
            ],
            result: {
              "http.status": "200",
            },
          },
        ]}
      />
    ));

    expect(screen.getByRole("heading", { name: "Tasks" })).toBeInTheDocument();
    expect(screen.getAllByText("HTTP request")).toHaveLength(2);
    expect(screen.getByRole("heading", { name: "Executions" })).toBeInTheDocument();
    expect(screen.getByText("success")).toBeInTheDocument();
    expect(screen.getByText("method")).toBeInTheDocument();
    expect(screen.getByText("GET")).toBeInTheDocument();
    expect(screen.getByText("Routing request to component catalog.")).toBeInTheDocument();
    expect(screen.getByText("http.status")).toBeInTheDocument();
    expect(screen.getByText("200")).toBeInTheDocument();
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
