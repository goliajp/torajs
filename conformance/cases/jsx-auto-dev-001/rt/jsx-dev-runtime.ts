// A stand-in for `react/jsx-dev-runtime`: each call prints back the
// six arguments it was given, so the output shows how every element
// was lowered.

export const Fragment = "Fragment";

export function show(v: any): string {
  if (typeof v === "string") return JSON.stringify(v);
  if (typeof v === "function") return "fn " + v.name;
  if (Array.isArray(v)) return "[" + v.map(show).join(", ") + "]";
  if (v !== null && typeof v === "object") {
    return "{" + Object.keys(v).map((k) => k + ": " + show(v[k])).join(", ") + "}";
  }
  return String(v);
}

export function jsxDEV(
  type: any,
  props: any,
  key: any,
  isStaticChildren: any,
  source: any,
  self: any,
): string {
  const args = [show(type), show(props), show(key), show(isStaticChildren), show(source)];
  return "jsxDEV(" + args.join(", ") + ", " + typeof self + ")";
}
