// an undefined through an `any` function value into a typed receiver: a keyed write, `in`, delete and an optional index
function wa(x: number[], k: any): any { x[k] = 5; return x[0] }
function ws(x: number[], k: string): any { x[k as any] = 5; return x[0] }
function ia(x: number[], k: any): any { return k in x }
function is(x: number[], k: string): any { return k in x }
function da(x: number[], k: any): any { return delete x[k] }
function oa(x: number[], k: any): any { return x?.[k] }
function os(x: number[], k: string): any { return x?.[k as any] }
const gs: [string, any, any][] = [["wa", wa, 0], ["ws", ws, "0"], ["ia", ia, 0], ["is", is, "0"], ["da", da, 0], ["oa", oa, 0], ["os", os, "0"]];
for (const [n, g, k] of gs) {
  try { console.log(n, "u", g(undefined, k)) } catch (e) { console.log(n, "u", e instanceof TypeError) }
  try { console.log(n, "n", g(null, k)) } catch (e) { console.log(n, "n", e instanceof TypeError) }
  try { console.log(n, "v", g([4, 5], k)) } catch (e) { console.log(n, "v", e instanceof TypeError) }
}
let order = "";
function wo(x: number[], k: any): void { x[k] = (order += "v", 1) }
const fwo: any = wo;
try { fwo(undefined, (order += "k", 0)) } catch (e) { order += "T" }
console.log(order);
