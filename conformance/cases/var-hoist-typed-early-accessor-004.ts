// §10.2.11 — a typed `var` written ahead of its declaration holding a
// literal whose setter stores a fraction into an integer-initialized
// field reads the fraction back
p = { n: 1, set v(x: number) { this.n = x; } };
p.v = 2.5;
console.log(p.n);
var p = { n: 4, set v(x: number) { this.n = x; } };
p.v = 0.25;
console.log(p.n);

function body(): number {
  q = { n: 1, set v(x: number) { this.n = x; } };
  q.v = 2.5;
  const before = q.n;
  var q = { n: 4, set v(x: number) { this.n = x; } };
  q.v = 0.25;
  return before + q.n;
}
console.log(body());

function nested(): number {
  r = { inner: { n: 1, set v(x: number) { this.n = x; } } };
  r.inner.v = 1.5;
  const before = r.inner.n;
  var r = { inner: { n: 2, set v(x: number) { this.n = x; } } };
  r.inner.v = 0.5;
  return before + r.inner.n;
}
console.log(nested());
