function f_bigint(x: bigint): void { console.log(typeof x, String(x)); }
function f_Date(x: Date): void { console.log(typeof x, String(x)); }
function f_Map(x: Map<string, number>): void { console.log(typeof x, String(x)); }
function f_symbol(x: symbol): void { console.log(typeof x, String(x)); }
function f_optnum(x?: number): void { console.log(typeof x, String(x)); }
function f_lit(x: "a" | "b"): void { console.log(typeof x, String(x)); }
function f_lit1(x: "a"): void { console.log(typeof x, String(x)); }
console.log("fn/bigint/miss");
{ const g: any = f_bigint; g(); }
console.log("fn/bigint/str");
{ const g: any = f_bigint; g("s"); }
console.log("fn/bigint/num");
{ const g: any = f_bigint; g(7); }
console.log("fn/Date/miss");
{ const g: any = f_Date; g(); }
console.log("fn/Date/str");
{ const g: any = f_Date; g("s"); }
console.log("fn/Date/num");
{ const g: any = f_Date; g(7); }
console.log("fn/Map/miss");
{ const g: any = f_Map; g(); }
console.log("fn/Map/str");
{ const g: any = f_Map; g("s"); }
console.log("fn/Map/num");
{ const g: any = f_Map; g(7); }
console.log("fn/symbol/miss");
{ const g: any = f_symbol; g(); }
console.log("fn/symbol/str");
{ const g: any = f_symbol; g("s"); }
console.log("fn/symbol/num");
{ const g: any = f_symbol; g(7); }
console.log("fn/optnum/miss");
{ const g: any = f_optnum; g(); }
console.log("fn/optnum/str");
{ const g: any = f_optnum; g("s"); }
console.log("fn/optnum/num");
{ const g: any = f_optnum; g(7); }
console.log("fn/lit/miss");
{ const g: any = f_lit; g(); }
console.log("fn/lit/str");
{ const g: any = f_lit; g("s"); }
console.log("fn/lit/num");
{ const g: any = f_lit; g(7); }
console.log("fn/lit1/miss");
{ const g: any = f_lit1; g(); }
console.log("fn/lit1/str");
{ const g: any = f_lit1; g("s"); }
console.log("fn/lit1/num");
{ const g: any = f_lit1; g(7); }
console.log("call/bigint/miss");
{ const g: any = f_bigint; g.call(null); }
console.log("call/bigint/str");
{ const g: any = f_bigint; g.call(null, "s"); }
console.log("call/bigint/num");
{ const g: any = f_bigint; g.call(null, 7); }
console.log("call/Date/miss");
{ const g: any = f_Date; g.call(null); }
console.log("call/Date/str");
{ const g: any = f_Date; g.call(null, "s"); }
console.log("call/Date/num");
{ const g: any = f_Date; g.call(null, 7); }
console.log("call/Map/miss");
{ const g: any = f_Map; g.call(null); }
console.log("call/Map/str");
{ const g: any = f_Map; g.call(null, "s"); }
console.log("call/Map/num");
{ const g: any = f_Map; g.call(null, 7); }
console.log("call/symbol/miss");
{ const g: any = f_symbol; g.call(null); }
console.log("call/symbol/str");
{ const g: any = f_symbol; g.call(null, "s"); }
console.log("call/symbol/num");
{ const g: any = f_symbol; g.call(null, 7); }
console.log("call/optnum/miss");
{ const g: any = f_optnum; g.call(null); }
console.log("call/optnum/str");
{ const g: any = f_optnum; g.call(null, "s"); }
console.log("call/optnum/num");
{ const g: any = f_optnum; g.call(null, 7); }
console.log("call/lit/miss");
{ const g: any = f_lit; g.call(null); }
console.log("call/lit/str");
{ const g: any = f_lit; g.call(null, "s"); }
console.log("call/lit/num");
{ const g: any = f_lit; g.call(null, 7); }
console.log("call/lit1/miss");
{ const g: any = f_lit1; g.call(null); }
console.log("call/lit1/str");
{ const g: any = f_lit1; g.call(null, "s"); }
console.log("call/lit1/num");
{ const g: any = f_lit1; g.call(null, 7); }
class C_bigint { m(x: bigint): void { console.log(typeof x, String(x)); } }
class C_Date { m(x: Date): void { console.log(typeof x, String(x)); } }
class C_Map { m(x: Map<string, number>): void { console.log(typeof x, String(x)); } }
class C_symbol { m(x: symbol): void { console.log(typeof x, String(x)); } }
class C_optnum { m(x?: number): void { console.log(typeof x, String(x)); } }
class C_lit { m(x: "a" | "b"): void { console.log(typeof x, String(x)); } }
class C_lit1 { m(x: "a"): void { console.log(typeof x, String(x)); } }
console.log("inst/bigint/miss");
{ const o: any = new C_bigint(); o.m(); }
console.log("inst/bigint/str");
{ const o: any = new C_bigint(); o.m("s"); }
console.log("inst/bigint/num");
{ const o: any = new C_bigint(); o.m(7); }
console.log("inst/Date/miss");
{ const o: any = new C_Date(); o.m(); }
console.log("inst/Date/str");
{ const o: any = new C_Date(); o.m("s"); }
console.log("inst/Date/num");
{ const o: any = new C_Date(); o.m(7); }
console.log("inst/Map/miss");
{ const o: any = new C_Map(); o.m(); }
console.log("inst/Map/str");
{ const o: any = new C_Map(); o.m("s"); }
console.log("inst/Map/num");
{ const o: any = new C_Map(); o.m(7); }
console.log("inst/symbol/miss");
{ const o: any = new C_symbol(); o.m(); }
console.log("inst/symbol/str");
{ const o: any = new C_symbol(); o.m("s"); }
console.log("inst/symbol/num");
{ const o: any = new C_symbol(); o.m(7); }
console.log("inst/optnum/miss");
{ const o: any = new C_optnum(); o.m(); }
console.log("inst/optnum/str");
{ const o: any = new C_optnum(); o.m("s"); }
console.log("inst/optnum/num");
{ const o: any = new C_optnum(); o.m(7); }
console.log("inst/lit/miss");
{ const o: any = new C_lit(); o.m(); }
console.log("inst/lit/str");
{ const o: any = new C_lit(); o.m("s"); }
console.log("inst/lit/num");
{ const o: any = new C_lit(); o.m(7); }
console.log("inst/lit1/miss");
{ const o: any = new C_lit1(); o.m(); }
console.log("inst/lit1/str");
{ const o: any = new C_lit1(); o.m("s"); }
console.log("inst/lit1/num");
{ const o: any = new C_lit1(); o.m(7); }
class S_bigint { static s(x: bigint): void { console.log(typeof x, String(x)); } }
class S_Date { static s(x: Date): void { console.log(typeof x, String(x)); } }
class S_Map { static s(x: Map<string, number>): void { console.log(typeof x, String(x)); } }
class S_symbol { static s(x: symbol): void { console.log(typeof x, String(x)); } }
class S_optnum { static s(x?: number): void { console.log(typeof x, String(x)); } }
class S_lit { static s(x: "a" | "b"): void { console.log(typeof x, String(x)); } }
class S_lit1 { static s(x: "a"): void { console.log(typeof x, String(x)); } }
console.log("stat/bigint/miss");
{ const k: any = S_bigint; k.s(); }
console.log("stat/bigint/str");
{ const k: any = S_bigint; k.s("s"); }
console.log("stat/bigint/num");
{ const k: any = S_bigint; k.s(7); }
console.log("stat/Date/miss");
{ const k: any = S_Date; k.s(); }
console.log("stat/Date/str");
{ const k: any = S_Date; k.s("s"); }
console.log("stat/Date/num");
{ const k: any = S_Date; k.s(7); }
console.log("stat/Map/miss");
{ const k: any = S_Map; k.s(); }
console.log("stat/Map/str");
{ const k: any = S_Map; k.s("s"); }
console.log("stat/Map/num");
{ const k: any = S_Map; k.s(7); }
console.log("stat/symbol/miss");
{ const k: any = S_symbol; k.s(); }
console.log("stat/symbol/str");
{ const k: any = S_symbol; k.s("s"); }
console.log("stat/symbol/num");
{ const k: any = S_symbol; k.s(7); }
console.log("stat/optnum/miss");
{ const k: any = S_optnum; k.s(); }
console.log("stat/optnum/str");
{ const k: any = S_optnum; k.s("s"); }
console.log("stat/optnum/num");
{ const k: any = S_optnum; k.s(7); }
console.log("stat/lit/miss");
{ const k: any = S_lit; k.s(); }
console.log("stat/lit/str");
{ const k: any = S_lit; k.s("s"); }
console.log("stat/lit/num");
{ const k: any = S_lit; k.s(7); }
console.log("stat/lit1/miss");
{ const k: any = S_lit1; k.s(); }
console.log("stat/lit1/str");
{ const k: any = S_lit1; k.s("s"); }
console.log("stat/lit1/num");
{ const k: any = S_lit1; k.s(7); }
