// A stand-in for `react/jsx-dev-runtime` that reports the element's
// tag and the `self` it was handed.

export const Fragment = "Fragment";

export function jsxDEV(
  type: any,
  props: any,
  key: any,
  isStaticChildren: any,
  source: any,
  self: any,
): string {
  let who: string;
  if (self === undefined) who = "undefined";
  else if (typeof self === "function") who = "class " + self.name;
  else if (self !== null && typeof self === "object" && "tag" in self) who = "this " + self.tag;
  else who = typeof self;
  return type + " self=" + who;
}
