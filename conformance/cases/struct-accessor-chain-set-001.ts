// §10.1.9.2 OrdinarySet — assigning through a receiver whose chain
// reaches a struct's class setter calls that setter with the receiver
// as `this`; the receiver grows no own property under the accessor's
// name (it used to create one and never run the setter)
class C {
  a: number = 1;
  get g(): number { return this.a + 10; }
  set g(v: number) { this.a = v; }
}
const p = new C();
const o: any = Object.create(p);
o.g = 5;
console.log(o.g, p.g, p.a, o.a);
console.log(o.hasOwnProperty("g"), o.hasOwnProperty("a"));
const deep: any = Object.create(Object.create(new C()));
deep.g = 7;
console.log(deep.g, deep.hasOwnProperty("g"), deep.hasOwnProperty("a"));
const typed = Object.create(new C()) as C;
typed.g = 4;
console.log(typed.g, typed.a);
// the setter writes `this`, read back from the receiver and the proto
class D {
  x: number = 2;
  get g(): number { return this.x * 3; }
  set g(v: number) { this.x = v + 1; }
}
const base = new D();
const r: any = Object.create(base);
r.g = 4;
console.log(r.x, base.x, r.g, base.g, Object.keys(r).join(","));
// a set-only accessor and a re-parented struct
class W { n: number = 0; set only(v: number) { this.n = v * 2; } }
const wo: any = Object.create(new W());
wo.only = 4;
console.log(wo.n, wo.hasOwnProperty("n"), wo.hasOwnProperty("only"));
class X { z: number = 0; }
const x: any = new X();
Object.setPrototypeOf(x, new C());
x.g = 6;
console.log(x.g, x.hasOwnProperty("a"), x.hasOwnProperty("g"));
// a getter-only accessor still refuses, loudly in strict code
class F { get k(): number { return 1; } }
const fo: any = Object.create(new F());
try { (function () { "use strict"; fo.k = 2; })(); console.log("no throw"); } catch (e) { console.log("TypeError", e instanceof TypeError); }
console.log(fo.k, fo.hasOwnProperty("k"));
// a hot loop through the inherited pair
let total = 0;
const hot: any = Object.create(new C());
for (let i = 0; i < 1000; i++) { hot.g = i; total += hot.g; }
console.log(total);
