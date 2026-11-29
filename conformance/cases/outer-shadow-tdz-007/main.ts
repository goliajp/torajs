// §14.2.2 + §10.4.6.8 — in a module graph, a block's own const shadows an
// imported binding of the same name from the block's first statement, so
// a call written before the declaration throws instead of reaching the
// import. The namespace object of the same module names its bindings
// without reading them: building it before the module's declarations
// is not a dead-zone read, and every field reads its binding when the
// field is read.
import { h, k } from "./lib.ts";
import * as ns from "./lib.ts";

console.log("import", h(2), k, ns.k, ns.h(3));
console.log("keys", Object.keys(ns).join(","));
{
  try {
    console.log("read", h(2));
  } catch (e) {
    console.log("caught", (e as Error).name);
  }
  const h = (n: number) => n + 1000;
  console.log("block", h(2));
}
function g(): string {
  try {
    console.log("read", k);
  } catch (e) {
    console.log("caught", (e as Error).name);
  }
  const k = "inner";
  return k + ns.k;
}
console.log(g(), h(4));
console.log("live", ns.bump(), ns.n);
