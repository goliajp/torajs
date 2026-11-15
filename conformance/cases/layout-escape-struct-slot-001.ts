// An object whose `b` is `any` by the return type of the function that
// made it, bound at an inline object type with a nested object field:
// the binding and the source are one object, and `q.b` is the object
// `b` holds.
const inner = { k: 7 };
function mkh(): { b: any } {
  return { b: inner };
}
const h = mkh();
const q: { b: { k: number } } = h;
console.log(q.b.k, q === h, q.b === inner);
q.b.k = 9;
console.log(inner.k, h.b.k);
inner.k = 11;
console.log(q.b.k);
