// An object literal held in a class field is released by the class's
// own release fn. Before that, a second binding of the literal went
// away while the field still held it, which may leave it a cycle
// candidate; the class release must not free it out from under the
// collector, which runs once enough candidates pile up.
type Inner = { n: number; o: any };
class Holder {
  inner: Inner;
  constructor(i: Inner) {
    this.inner = i;
  }
}
function make(i: number): number {
  const inner: Inner = { n: i, o: null };
  const h = new Holder(inner);
  return h.inner.n;
}
function ring(i: number): number {
  const inner: Inner = { n: i, o: null };
  const h = new Holder(inner);
  inner.o = h;
  return h.inner.n * 2;
}
let s = 0;
for (let i = 0; i < 3000; i++) s += make(i);
for (let i = 0; i < 3000; i++) s += ring(i);
console.log(s);
