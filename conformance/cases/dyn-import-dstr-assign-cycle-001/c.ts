import { g, k } from "./m.ts";

export let p: number = 0;
export let q: number = 0;
console.log("c runs", k);
[p, q] = [k * 10, k + 1];
export function h(): string {
  return p + " " + q + " " + g();
}
