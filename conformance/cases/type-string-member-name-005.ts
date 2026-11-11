// An absent optional member read through a literal key answers
// undefined, as the same read through a dotted name does.
type T = { "c|d"?: number; cd?: number; k: number };
const o: T = { k: 1 };
console.log(o["c|d"], o.cd, o["cd"]);
const p: T = { k: 1, "c|d": 4, cd: 5 };
console.log(p["c|d"], p.cd);
function f(x: { "e-f"?: number; g?: number }) { return [x["e-f"], x.g]; }
console.log(f({}), f({ "e-f": 2, g: 3 }));
type U = { 0?: number; k: number };
const u: U = { k: 2 };
console.log(u[0], u["0"]);
type S = { "s-t"?: string; "b-c"?: boolean; "o-p"?: { a: number }; k: number };
const so: S = { k: 1 };
console.log(so["s-t"], so["b-c"], so["o-p"]);
console.log(typeof so["s-t"], so["s-t"] === undefined, so["s-t"]?.length);
const sp: S = { k: 1, "s-t": "x", "b-c": true, "o-p": { a: 3 } };
console.log(sp["s-t"], sp["b-c"], sp["o-p"]?.a, sp["s-t"]!.length);
type N = { "n-m"?: number; k: number };
const n: N = { k: 0 };
console.log(typeof n["n-m"], n["n-m"] === undefined, (n["n-m"] ?? 9) + 1);
