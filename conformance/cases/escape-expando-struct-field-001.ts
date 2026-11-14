// A literal given an expando property, held in a field of another
// literal that is passed to a parameter of a structural type: the
// parameter reads the field's own value, bound and destructured.
const e = { k: 7 };
(e as any).tag = "t";
const h = { b: e };
function f(o: { b: { k: number } }): number {
  return o.b.k;
}
function g({ b }: { b: { k: number } }): number {
  return b.k;
}
console.log(f(h), g(h), (h.b as any).tag);
