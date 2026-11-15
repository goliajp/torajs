// An object whose `b` is `any` by the return type of the function that
// made it, cast to an object type with a nested object field: the cast
// moves nothing, so `b` still holds what the function put there, a
// number or an object, and reads of the cast value answer that. The
// reads of a `b` holding a number that tr refuses are in
// layout-escape-struct-slot-020.
type P = { b: { k: number } };
const inner = { z: 1, k: 8 };
function mkh(): { b: any } {
  return { b: 5 };
}
function mk2(): { b: any } {
  return { b: inner };
}
function show(q: P): string {
  return typeof q.b;
}
const q = mkh() as P;
console.log(typeof q.b, JSON.stringify(q), JSON.stringify(mkh() as P));
const r = mk2() as P;
console.log(typeof r.b, r.b.k, (mk2() as P).b.k, r.b === inner, show(r));
r.b.k = 9;
console.log(inner.k, show(r), show(mk2() as P), JSON.stringify(r));
