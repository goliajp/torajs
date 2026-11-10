function f(x: number): void {
  console.log("fn", typeof x, x === undefined, x + 1, String(x), `${x}`, x ?? 5, x == null, "" + x, Number.isNaN(x));
}
class K {
  m(x: number): void {
    console.log("method", typeof x, x === undefined, x + 1, String(x), `${x}`, x ?? 5, x == null, "" + x);
  }
  static s(x: number): void {
    console.log("static", typeof x, String(x), x ?? 5);
  }
}
function copy(x: number): number { const y = x; return y; }
function str(x: number): string { return x.toString(); }
{ const g: any = f; g(); }
{ const g: any = f; g.call(null); }
{ const o: any = new K(); o.m(); }
{ const k: any = K; k.s(); }
{ const g: any = copy; console.log("copy", g()); }
{ const g: any = str; try { console.log(g()); } catch (e) { console.log("str", e instanceof TypeError); } }
{ const g: any = f; g(2); g.call(null, 2.5); }
{ const o: any = new K(); o.m(4); }
f(3);
new K().m(5);
K.s(6);
console.log(copy(7), str(8));
// a parameter some typed call hands an out-of-range read keeps the sentinel itself
function h(x: number): void { console.log("h", typeof x, String(x), x ?? 5); }
const xs: number[] = [1];
h(xs[7]);
{ const g: any = h; g(); g(2); }
