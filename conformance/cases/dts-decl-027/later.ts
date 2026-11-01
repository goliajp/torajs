import type { T } from "pkg";
import { f } from "pkg";

console.log("later runs");
export function later(): T {
  return f(10);
}
