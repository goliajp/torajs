import { f } from "./c.ts";

console.log("m runs");
export const k = 3;
export function g(): number {
  return f() + k;
}
