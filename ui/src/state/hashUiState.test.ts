import { afterEach, describe, expect, it, vi } from "vitest";

import {
  onHashUiStateChange,
  parseHashUiState,
  writeSelectedComponentToHash,
} from "./hashUiState";

describe("hash UI state", () => {
  afterEach(() => {
    window.location.hash = "";
    vi.restoreAllMocks();
  });

  it("returns an empty state for empty hashes", () => {
    expect(parseHashUiState("")).toEqual({ selectedComponent: undefined });
    expect(parseHashUiState("#")).toEqual({ selectedComponent: undefined });
  });

  it("parses selected components from the extensible state parameter", () => {
    const state = new URLSearchParams({
      selectedComponent: "api-gateway",
      future: "kept",
    });
    const hash = new URLSearchParams({ state: state.toString() }).toString();

    expect(parseHashUiState(`#${hash}`)).toEqual({ selectedComponent: "api-gateway" });
  });

  it("writes selected components while preserving unknown state keys", () => {
    const state = new URLSearchParams({ viewMode: "graph" });
    window.location.hash = new URLSearchParams({ state: state.toString() }).toString();

    writeSelectedComponentToHash("component-catalog");

    const hashParameters = new URLSearchParams(window.location.hash.slice(1));
    const stateParameters = new URLSearchParams(hashParameters.get("state") ?? "");

    expect(stateParameters.get("selectedComponent")).toBe("component-catalog");
    expect(stateParameters.get("viewMode")).toBe("graph");
  });

  it("notifies listeners when the hash changes", () => {
    const listener = vi.fn();
    const unsubscribe = onHashUiStateChange(listener);
    const state = new URLSearchParams({ selectedComponent: "runtime-store" });

    window.location.hash = new URLSearchParams({ state: state.toString() }).toString();
    window.dispatchEvent(new HashChangeEvent("hashchange"));

    expect(listener).toHaveBeenCalledWith({ selectedComponent: "runtime-store" });

    unsubscribe();
  });
});
