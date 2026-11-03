import * as a from "./a.ts";
export function peek(): string {
  const ks = ["s", "arr", "o"];
  const dyn = ks.map((k) => String(a[k])).join("|");
  const vals = Object.values(a).map((v) => typeof v).join(",");
  return [typeof a.s, String(a.s), typeof a.arr, String(a.arr), typeof a.o, JSON.stringify(a.o), String(a.n), dyn, vals].join(" ");
}
export function later(): void {
  Promise.resolve().then(() => console.log("later", peek()));
}
