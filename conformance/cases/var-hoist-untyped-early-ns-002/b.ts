import * as a from "./a.ts";
export function peek(): string {
  const ks = ["arr", "o", "p", "f"];
  const dyn = ks.map((k) => typeof a[k]).join("|");
  const fv = typeof a.f === "function" ? String(a.f()) : "none";
  return [String(a.arr), JSON.stringify(a.o), JSON.stringify(a.p), fv, dyn].join(" ");
}
export function later(): void {
  Promise.resolve().then(() => console.log("later", peek()));
}
