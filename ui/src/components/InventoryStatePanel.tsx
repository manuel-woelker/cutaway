type InventoryStatePanelProps = {
  title: string;
  message: string;
  tone?: "neutral" | "error";
};

/** Loading and error state presentation for inventory retrieval. */
export function InventoryStatePanel(props: InventoryStatePanelProps) {
  return (
    <section
      classList={{ "state-panel": true, error: props.tone === "error" }}
      aria-live={props.tone === "error" ? undefined : "polite"}
      role={props.tone === "error" ? "alert" : undefined}
    >
      <h2>{props.title}</h2>
      <p>{props.message}</p>
    </section>
  );
}
