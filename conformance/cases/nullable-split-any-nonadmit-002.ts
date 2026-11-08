// an `undefined` through an `any` function value into slots whose annotation does not admit it
function eq(x: number[]): string { return x === undefined ? "U" : x === null ? "N" : "A" }
function idx(x: number[]): number { return x[0] }
function push(x: number[]): number { return x.push(1) }
function each(x: number[]): number { let s = 0; for (const v of x) s += v; return s }
function mapped(x: number[]): string { return x.map(v => v + 1).join(",") }
function spread(x: number[]): number { return [...x].length }
function json(x: number[]): string { return String(JSON.stringify(x)) }
function get(x: Map<string, number>): number | undefined { return x.get("a") }
function has(x: Map<string, number>): boolean { return x.has("a") }
function sset(x: Set<number>): number { return x.size }
function meq(x: Map<string, number> | null): string { return x === undefined ? "U" : x === null ? "N" : "M" }
function tof(x: number[]): string { return typeof x }
const gs: [string, any][] = [["eq", eq], ["idx", idx], ["push", push], ["each", each], ["mapped", mapped],
  ["spread", spread], ["json", json], ["get", get], ["has", has], ["sset", sset], ["meq", meq], ["tof", tof]];
for (const [n, g] of gs) {
  try { console.log(n, "u", g(undefined)) } catch (e) { console.log(n, "u", e instanceof TypeError) }
  try { console.log(n, "n", g(null)) } catch (e) { console.log(n, "n", e instanceof TypeError) }
}
