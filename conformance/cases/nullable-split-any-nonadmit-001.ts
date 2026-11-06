// an `undefined` through an `any` function value into a slot that does not admit it
function len(x: number[]): number { return x.length }
function sz(x: Map<string, number>): number { return x.size }
function cl(x: (() => number) | null): number { return x === null ? -1 : x() }
const gs: [string, any][] = [["len", len], ["sz", sz], ["cl", cl]];
for (const [n, g] of gs) {
  try { console.log(n, "u", g(undefined)) } catch (e) { console.log(n, "u", e instanceof TypeError) }
  try { console.log(n, "n", g(null)) } catch (e) { console.log(n, "n", e instanceof TypeError) }
}
