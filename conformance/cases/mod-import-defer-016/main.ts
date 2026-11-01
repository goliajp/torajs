// an import() whose module throws before its bindings are initialized:
// every string-keyed face of a deferred namespace of it rethrows that
// error, and none reads the bindings' dead zone
import { log } from "./log.ts";

let first: unknown;
try {
  await import("./bad.ts");
} catch (e) {
  first = e;
}
const holder: any = await import("./holder.ts");
const seen: string[] = [];
const probes: Array<() => unknown> = [
  () => holder.bad.w,
  () => holder.bad.n,
  () => "w" in holder.bad,
  () => Object.keys(holder.bad),
  () => Object.getOwnPropertyDescriptor(holder.bad, "n"),
];
for (const p of probes) {
  try {
    p();
    seen.push("read");
  } catch (e) {
    seen.push(e === first ? "same" : String(e));
  }
}
console.log(seen.join(","), typeof holder.bad[Symbol.toStringTag]);
console.log(log.join(","));
