import { render, screen } from "@solidjs/testing-library";
import { afterEach, describe, expect, it } from "vitest";

import { inventory } from "../test/fixtures";
import { InventoryWorkspace } from "./InventoryWorkspace";

describe("InventoryWorkspace", () => {
  afterEach(() => {
    window.location.hash = "";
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
});
