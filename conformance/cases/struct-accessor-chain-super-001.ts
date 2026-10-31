// a class accessor whose body goes through `super` and reads `this`,
// reached through another receiver's chain, runs against that
// receiver (§10.1.8.1 / §10.1.9.2, §13.3.7.3 thisValue)
class C {
  a: number = 1;
  _v: number = 0;
  get g(): number { return this.a * 2; }
  set s(v: number) { this._v = v * 10; }
}
class D extends C {
  get h(): number { return super.g + this.a; }
  set k(v: number) { super.s = v; this._v = this._v + v; }
}
const d = new D();
const o: any = Object.create(d);
o.a = 5;
console.log(o.h, d.h);
o.k = 3;
console.log(o._v, d._v, o.hasOwnProperty("_v"), o.hasOwnProperty("k"));
d.k = 2;
console.log(d._v, o._v);
console.log(Reflect.get(d, "h", { a: 40 }));
// a method calling super, re-bound or inherited, and an owner two
// links up
class A { a: number = 1; m(): number { return this.a * 100; } get w(): number { return this.a - 1; } }
class B extends A {}
class E extends B {
  m(): number { return super.m() + this.a; }
  get w(): number { return super.w * 2 + this.a; }
}
const e: any = Object.create(new E());
e.a = 3;
console.log(e.m(), e.w, new E().m(), new E().w);
console.log(E.prototype.m.call({ a: 4 }));
