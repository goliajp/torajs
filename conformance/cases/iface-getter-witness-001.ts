"use strict";
type V = { val: number };
class B { get val() { return 1.5; } }
class C { val = 7; }
class D {
  n = 2;
  get val(): number { return this.n * 10; }
  set val(v: number) { this.n = v; }
}
class E extends D {}
function f(x: V) { return x.val; }
function put(x: V, v: number) { x.val = v; }
console.log(f(new B()), f(new C()), f({ val: 3 }), f(new D()), f(new E()));
const d = new D();
put(d, 4);
console.log(d.n, f(d));
try {
  put(new B(), 9);
  console.log("no throw");
} catch (e) {
  console.log((e as Error).constructor.name);
}
const vs: V[] = [new B(), new C(), new D()];
let sum = 0;
for (const v of vs) sum += v.val;
console.log(sum);
