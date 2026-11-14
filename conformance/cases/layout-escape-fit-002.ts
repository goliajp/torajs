// An annotated binding of an object whose `b` is `any` only by the
// return type of the function that made it: no source in this body
// writes the `any`, so the binding is admitted.
type P = { b: { k: number } };
function mkh(): { b: any } {
  return { b: { k: 7 } };
}
const q: P = mkh();
console.log(q.b.k);
