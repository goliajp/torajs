import { h } from "./c.ts";

export let k: number = 1;
console.log("m runs", k);
[k] = [4];
export function g(): number {
  return k;
}
export function viaC(): string {
  return h();
}
