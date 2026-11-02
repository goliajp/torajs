// a and b each bind `ns` to the namespace of a different module
import * as ns from "./p.ts";
export const fromA = ns.v;
export function keysA() {
  return Object.keys(ns).join(",");
}
