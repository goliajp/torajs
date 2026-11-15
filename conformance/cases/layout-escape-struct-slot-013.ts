// A field read by name whose value fails the cast into the field's
// object type raises a TypeError, the only raise in its function: the
// caller's handler around the call catches it.
type P = { b: { k: number } };
function mk(): { b: any } {
  return { b: JSON.parse("null") };
}
function read(q: P): number {
  return q.b.k;
}
const h = mk();
try {
  console.log(read(h));
} catch (e) {
  console.log("caught", e instanceof TypeError);
}
console.log("after");
