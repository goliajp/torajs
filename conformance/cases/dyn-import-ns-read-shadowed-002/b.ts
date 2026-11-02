import * as ns from "./a.ts";

class K {}
function g1() { const x = 5; return ns.x + x * 0; }
function g2(x: number) { return ns.x + x * 0; }
function tryit(f: () => number): string {
  try {
    return "" + f();
  } catch (e: any) {
    return e.name;
  }
}
export const early = [tryit(g1), tryit(() => g2(3))].join(" ");
export function probe(): string {
  return [tryit(g1), tryit(() => g2(3))].join(" ");
}
export const k = new K() instanceof K;
