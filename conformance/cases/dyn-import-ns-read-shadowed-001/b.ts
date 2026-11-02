import * as ns from "./a.ts";

class K {}
function g1() { const x = 5; return ns.x; }
function g2(x: number) { return ns.x + x * 0; }
function g3() { try { throw 7; } catch (x) { return ns.x; } }
const g4 = (x: number) => ns.x + x * 0;
function g5() { let r = 0; for (const x of [9]) { r = ns.x + x * 0; } return r; }
function plain() { return ns.x; }
export function probe(): string {
  return [g1(), g2(6), g3(), g4(8), g5(), plain()].join(" ");
}
export const k = new K() instanceof K;
