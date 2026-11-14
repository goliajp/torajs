// An annotated binding over an object a function hands back with a
// field typed `any`: the field holds an object of another layout, so
// the annotated member reads `undefined`, and a write adds it.
type P = { b: { k: number } };
function mkh(): { b: any } {
  return { b: { z: 1 } };
}
const h = mkh();
const q: P = h;
console.log(q === h, q.b.k);
q.b.k = 3;
console.log(JSON.stringify(h.b), q.b.k);
