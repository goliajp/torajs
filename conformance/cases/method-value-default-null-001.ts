// Only an undefined argument takes a default (§10.2.11): a method value
// called with null binds null, the same as a call through the receiver.
class C {
  t(x: number | null = 1) { return Number(x) + 1; }
  s(v: string | null = "d") { return v + "!"; }
  static k(x: number | null = 5) { return x === null ? "null" : "x" + x; }
}
const c = new C();
const m = c.t;
console.log(m(null), m(undefined), m());
const s = c.s;
console.log(s(null), s(undefined), s());
const k = C.k;
console.log(k(null), k(undefined), k(), k(2));
console.log(C.k(null), C.k());
