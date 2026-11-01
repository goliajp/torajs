let probe: () => string = () => "unset";
export function setProbe(f: () => string): void { probe = f; }
export function callProbe(): string { return probe(); }
