import type { ComponentStatus } from "../types/componentInventory";

/** Human-readable labels for component health states. */
export const statusLabels = {
  healthy: "Healthy",
  degraded: "Degraded",
  busy: "Busy",
  unknown: "Unknown",
} satisfies Record<ComponentStatus, string>;
