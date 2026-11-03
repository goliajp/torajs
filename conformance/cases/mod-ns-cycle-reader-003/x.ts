// x reaches a's namespace through m's `export * as ns`, and runs
// before both m and a
import { ns } from "./m.ts";

console.log(typeof ns, typeof ns.f, ns.f());
try {
  console.log(ns.k);
} catch (e) {
  console.log((e as Error).name);
}
export function g() {
  return ns.k;
}
