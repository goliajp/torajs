// §16.1.7 — a script `var` is bound to undefined before any code runs:
// a binding written ahead of its declaration with a literal that nests
// a getter is read by a function, before and after the declaration
o5 = { inner: { get v() { return 3; } } };
function rd() { return o5.inner.v; }
console.log(rd());
var o5 = { inner: { get v() { return 4; } } };
console.log(rd());

p5 = { inner: { k: 2, get v() { return this.k * 5; } } };
function rp() { return p5.inner.v; }
console.log(rp());
var p5;
console.log(rp());

const c5 = { a: 1, inner: { deep: { get v() { return 7; }, set v(x: number) { console.log("set", x); } } } };
function rc() {
  c5.inner.deep.v = 8;
  return c5.a + c5.inner.deep.v;
}
console.log(rc());
