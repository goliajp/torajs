import { setProbe } from "./peek.ts";
setProbe(get);
function boom(): number {
  throw new Error("init failed");
}
function at(f: () => number): string {
  try {
    return String(f());
  } catch (e) {
    return e instanceof ReferenceError ? "tdz" : "other";
  }
}
function get(): string {
  return [at(() => a), at(() => b), at(() => c)].join(",");
}
console.log("before", get());
export let a: number = 1;
console.log("after a", get());
export const b: number = boom();
export let c: number = 3;
