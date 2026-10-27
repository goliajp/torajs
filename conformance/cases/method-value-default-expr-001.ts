// A method value binds a default that is no literal (§10.2.11) on an
// undefined argument however it is called: bare, through `.call`, or
// on a receiver typed `any`.
let K = 7;
class C {
  k = 1;
  t(x: number = K) { return x + 1; }
  u(x: number = Math.max(1, 2)) { return x * 10 + this.k; }
  v(b: boolean = K > 3, s: string = "s" + K) { return s + b; }
}
class D extends C {
  t(x: number = K * 2) { return x - 1; }
}
const c = new C();
const m = c.t;
const u = c.u;
console.log(m(), m(undefined), m(3));
console.log(m.call(c), m.call(c, undefined), m.call(c, 2));
console.log(u.call(c), u.call(c, undefined), u.call(c, 2));
const v = c.v;
console.log(v(), v(false), v(undefined, "q"));
const a: any = c;
console.log(a.t(), a.t(undefined), a.u(), a.u(undefined), a.v());
const base: C = new D();
const mb = base.t;
console.log(mb(), mb(undefined), mb(4));
K = 9;
console.log(m(), u.call(c), v());
