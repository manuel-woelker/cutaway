const stateHashKey = "state";
const selectedComponentKey = "selectedComponent";

/** Shareable UI state encoded in the URL hash. */
export type HashUiState = {
  selectedComponent?: string;
};

/** Parses shareable UI state from a URL hash. */
export function parseHashUiState(hash: string): HashUiState {
  const stateParameters = parseStateParameters(hash);
  const selectedComponent = stateParameters.get(selectedComponentKey) ?? undefined;

  return { selectedComponent };
}

/** Writes selected component state into the URL hash while preserving unknown state keys. */
export function writeSelectedComponentToHash(selectedComponent: string): void {
  const stateParameters = parseStateParameters(window.location.hash);
  stateParameters.set(selectedComponentKey, selectedComponent);

  window.location.hash = serializeStateHash(stateParameters);
}

/** Subscribes to browser hash changes. */
export function onHashUiStateChange(listener: (state: HashUiState) => void): () => void {
  const handleHashChange = () => listener(parseHashUiState(window.location.hash));

  window.addEventListener("hashchange", handleHashChange);
  return () => window.removeEventListener("hashchange", handleHashChange);
}

function parseStateParameters(hash: string): URLSearchParams {
  const hashText = hash.startsWith("#") ? hash.slice(1) : hash;
  const hashParameters = new URLSearchParams(hashText);

  return new URLSearchParams(hashParameters.get(stateHashKey) ?? "");
}

function serializeStateHash(stateParameters: URLSearchParams): string {
  const hashParameters = new URLSearchParams();
  hashParameters.set(stateHashKey, stateParameters.toString());
  return hashParameters.toString();
}
