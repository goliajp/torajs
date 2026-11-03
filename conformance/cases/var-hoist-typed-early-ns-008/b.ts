import * as a from "./a.ts";
const ks = ["s", "arr", "o"];
export function peek(): string {
  return [String(a.s), String(a.arr), JSON.stringify(a.o), ks.map((k) => String(a[k])).join("|")].join(" ");
}
export function probe(): void {
  console.log("b before", peek());
  a.put();
  console.log("b after", peek());
}
