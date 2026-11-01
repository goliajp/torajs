import * as ns from "./dep.ts";
export const x = 1;
export function keys(): string {
  return Object.keys(ns).join(",");
}
console.log("dep", keys(), ns.x);
