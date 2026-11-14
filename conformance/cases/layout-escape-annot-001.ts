// An annotated binding over an object whose field holds an expando
// literal: the binding is the object itself, and its field is the
// literal itself.
type P = { b: { k: number } };
const e = { k: 7 };
(e as any).tag = "t";
const h = { b: e };
const q: P = h;
console.log(q === h, q.b === e, q.b.k);
q.b.k = 9;
console.log(e.k, h.b.k, (q.b as any).tag);
