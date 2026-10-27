// A class method read off its owner is a function value: calling it
// with fewer arguments than parameters binds each default (§10.2.11),
// the same as a call through the receiver.
class C {
  t(x = 1) { return x + 1; }
  r(a: number, b = 10, ...rest: number[]) { return a + b + rest.length; }
  s2(s = "a", n = 2) { return s.repeat(n); }
  p(a: number, b = a * 2) { return a + b; }
  static s(x = 2, y = 3) { return x * y; }
}
const c = new C();
const m = new C().t;
console.log(m(), m(5), m(5, 6), m(undefined));
console.log(c.t(), c.t(4));
const r = c.r;
console.log(r(1), r(1, 2), r(1, 2, 3, 4));
const s2 = c.s2;
console.log(s2(), s2("b"), s2("c", 3));
const p = c.p;
console.log(p(1), p(1, 1), c.p(3), c.p(3, 0));
const f = C.s;
console.log(f(), f(4), f(4, 5), f(4, 5, 6));
const fs = [C.s];
console.log(fs[0](), C.s());
const k = C["s"];
console.log(k(9));
