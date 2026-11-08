// a returned object literal with super methods keeps its own type and
// layout at the caller, a concise arrow body included, and a literal
// nested in its properties gets its own home
const proto: any = { who() { return "who:" + this.tag; } };
function f(t: string) {
  return Object.setPrototypeOf({ tag: t, m() { return super.who(); } }, proto);
}
function g() {
  return { a: 1, b: "s", m() { return super.toString === Object.prototype.toString; } };
}
const mk = () => ({
  a: 3,
  inner: { k: 1, m() { return super.hasOwnProperty === Object.prototype.hasOwnProperty; } },
  m() { return super.valueOf === Object.prototype.valueOf; },
});
const o = g();
const n = o.a * 2 + o.b.length;
const q = mk();
console.log(f("x").m(), n, o.m(), q.a + q.inner.k, q.m(), q.inner.m());
