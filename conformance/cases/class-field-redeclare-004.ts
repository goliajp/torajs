// a bare redeclaration defines the field as undefined: typed readers,
// through the subclass or the base type, see undefined, not 0 / NaN
class P { x: number = 1.5; b: boolean = true; s: string = "s"; }
class Q extends P { x: number; b: boolean; s: string; }
const a = new Q();
const p: P = a;
function twice(n: number): number { return n * 2; }
console.log(a.x * 2, p.x + 1, twice(a.x), Math.max(a.x, 1), String(a.x), `${a.x}`);
console.log(typeof a.x, typeof p.x, a.x ?? 7, p.x ?? 8, JSON.stringify({ v: a.x, w: 1 }));
const xs: number[] = [a.x, p.x];
console.log(xs.length, xs[0], xs[1]);
console.log(a.b, p.b, a.b ? 1 : 2, !p.b, typeof a.b, a.s, p.s, typeof p.s, a.s ?? "d");
try { console.log(p.x.toFixed(1)); } catch (e) { console.log("TE1", e instanceof TypeError); }
try { console.log(a.s.length); } catch (e) { console.log("TE2", e instanceof TypeError); }
try { console.log(p.s.toUpperCase()); } catch (e) { console.log("TE3", e instanceof TypeError); }
let acc = 0;
for (let i = 0; i < 3; i++) acc += p.x;
console.log(acc, a.x === undefined, p.x == null, a.x! > 1);
const parr: P[] = [new P(), a];
for (const it of parr) console.log(it.x, it.x + 1, Math.floor(it.x), it.b, it.s);
