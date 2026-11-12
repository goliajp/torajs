// §20.2.1.1 with §10.2.1.2 — a `this` written inside a function nested
// in a dynamic function's body belongs to that nested function: it binds
// the nested function's own receiver, whatever the dynamic function
// itself is called with. The t262 S15.3.4.3_A8_T6 / S15.3.4.4_A7_T6
// shape builds a constructor this way and calls `new` on it.
const C: any = Function("function f(){this.p1=1;};return f").apply();
const made: any = new C();
console.log(made.p1);
const D: any = Function("function f(){this.p2=2;};return f").call();
console.log(new D().p2);
const g: any = Function("function f(){return this.v}; return f").call();
const o: any = { v: 3, g: g };
console.log(o.g());
console.log(g.call({ v: 7 }));
const h: any = Function("var k = function(){ return this.w }; return k")();
console.log(h.call({ w: "x" }));
const m: any = Function("return { v: 5, m() { return this.v } }")();
console.log(m.m());
// an arrow's `this` is the dynamic function's own (§8.3.4): a bare call
// of a sloppy dynamic function sees the global object
const a: any = Function("return (() => this)()");
console.log(a() === globalThis);
console.log("done");
