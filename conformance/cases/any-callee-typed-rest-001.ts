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
