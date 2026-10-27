// A method value read through a base-typed binding is the receiver's
// own method (§10.2.11 binds that method's defaults, not the base's):
// an override with its own default binds it, an override without one
// binds undefined. Calls through the receiver keep their own lane.
class A {
  t(x = 1) { return x + 10; }
  u(x = 3) { return x; }
}
class B extends A {
  t(x = 2) { return x + 20; }
  u(x: number) { return x * 2; }
}
const a: A = new B();
const m = a.t;
console.log(m(), m(5), m(undefined));
const n = a.u;
console.log(n(), n(4));
console.log(a.t(5), a.u(4));
const base: A = new A();
const mb = base.t;
const nb = base.u;
console.log(mb(), mb(5), nb(), nb(7), base.t(), base.u());
const ms = [a.t, base.t];
console.log(ms[0](), ms[1]());
