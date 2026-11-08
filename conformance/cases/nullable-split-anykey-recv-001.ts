// an undefined through an `any` function value into a typed receiver, read with a key no static lane answers
function ka(x: number[], k: any): any { return x[k] }
function ks(x: number[], k: string): any { return x[k as any] }
function kl(x: number[]): any { return x["length"] }
function km(x: Map<string, number>, k: any): any { return (x as any)[k] }
function ko(x: { a: number }, k: any): any { return (x as any)[k] }
const arr: any = [4, 5];
const map: any = new Map([["a", 1]]);
const obj: any = { a: 7 };
const gs: [string, any, any, any][] = [["ka", ka, 0, arr], ["ka-s", ka, "0", arr], ["ks", ks, "0", arr], ["kl", kl, 0, arr], ["km", km, "size", map], ["ko", ko, "a", obj]];
for (const [n, g, k, v] of gs) {
  try { console.log(n, "u", g(undefined, k)) } catch (e) { console.log(n, "u", e instanceof TypeError) }
  try { console.log(n, "n", g(null, k)) } catch (e) { console.log(n, "n", e instanceof TypeError) }
  try { console.log(n, "v", g(v, k)) } catch (e) { console.log(n, "v", e instanceof TypeError) }
}
let order = "";
function kk(x: number[]): any { return x[(order += "k", "0") as any] }
const fkk: any = kk;
try { fkk(undefined) } catch (e) { order += "T" }
console.log(order);
