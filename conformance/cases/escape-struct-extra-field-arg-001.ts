// A variable of an object type with more fields than a parameter's
// structural type is assignable to it (no fresh literal, no excess
// property check): the call is legal and reads the shared field.
const v = { a: 1, b: { k: 3 } };
function f(o: { b: { k: number } }): number {
  return o.b.k;
}
console.log(f(v));
