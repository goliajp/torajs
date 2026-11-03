// §10.2.11 — a typed `var` written ahead of its declaration whose
// literal nests another literal with a getter and a setter keeps the
// layout the nested literal lowers to
o = { inner: { k: 1, get v(): number { return this.k; } } };
console.log(o.inner.v);
var o = { inner: { k: 2, get v(): number { return this.k * 10; } } };
console.log(o.inner.v);

function body(): string {
  p = { inner: { k: 1, get v(): number { return this.k; }, set v(x: number) { this.k = x; } } };
  p.inner.v = 5;
  const before = p.inner.v;
  var p = { inner: { k: 2, get v(): number { return this.k * 10; }, set v(x: number) { this.k = x; } } };
  return before + " " + p.inner.v;
}
console.log(body());

function deep(): string {
  q = { a: 1, inner: { deep: { k: 1, get v(): number { return this.k; } } } };
  const before = q.inner.deep.v;
  var q = { a: 2, inner: { deep: { k: 2, get v(): number { return this.k * 10; } } } };
  return before + " " + q.inner.deep.v + " " + q.a;
}
console.log(deep());
