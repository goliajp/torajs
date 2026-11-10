function r1(...xs: number[]): void { console.log("rest/num", xs.length, typeof xs[0], String(xs[0])); }
function r2(...xs: string[]): void { console.log("rest/str", xs.length, typeof xs[0], String(xs[0])); }
function r3(...xs: bigint[]): void { console.log("rest/big", xs.length, typeof xs[0], String(xs[0])); }
function r4(a: number, ...xs: number[]): void { console.log("rest/lead", typeof a, xs.length, typeof xs[0], String(xs[0])); }
class K { m(...xs: number[]): void { console.log("rest/inst", xs.length, typeof xs[0], String(xs[0])); } }
class KS { static s(...xs: number[]): void { console.log("rest/stat", xs.length, typeof xs[0], String(xs[0])); } }
{ const g: any = r1; g("s"); g(); g(1, 2); g.call(null, "c"); }
{ const g: any = r3; g("s"); g(5n); }
{ const g: any = r2; g(3); }
{ const o: any = new K(); o.m("s"); }
{ const k: any = KS; k.s("s"); }
{ const g: any = r4; g(1, "s"); }
function ra(...xs: number[]) { return xs.reduce((p, q) => p + q, 0); }
function rb(...xs: number[]) { let s = 0; for (const x of xs) s += x * 2; return s; }
function rc(...xs: number[]) { try { return xs[0].toFixed(1); } catch (e) { return e instanceof TypeError; } }
{ const g: any = ra; console.log("rest/reduce", g(1, "2")); }
{ const g: any = rb; console.log("rest/forof", g("3", 1)); }
{ const g: any = rc; console.log("rest/try", g(1.25), g("s")); }
