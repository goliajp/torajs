// §13.2.5.5 — a literal's members are defined in source order, so a
// later data member replaces an earlier accessor of its name and a
// later accessor replaces an earlier data member, each in the place
// the first one took: literals nested in a top-level one a function
// reads
const a = { inner: { get x() { return 1; }, x: 9, get w() { return 2; } } };
const b = { inner: { x: 9, get x() { return 5; }, y: 3 } };
const c = { k: 1, inner: { deep: { x: 2, get x() { return 6; }, set x(v: number) { console.log("set", v); } } } };
function ra() { return a.inner.x + a.inner.w; }
function rb() { return b.inner.x + b.inner.y; }
function rc() {
  c.inner.deep.x = 4;
  return c.k + c.inner.deep.x;
}
console.log(ra(), Object.keys(a.inner).join(","));
console.log(rb(), Object.keys(b.inner).join(","));
console.log(rc(), Object.keys(c.inner.deep).join(","));
