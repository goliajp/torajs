// A call's result held in a local, then stored as a literal's field, by
// a field write, and handed to a method: the `any` under `b` is known
// from the call's return type only, so none is refused.
type P = { b: { k: number } };
function mkh(k: number): { b: any } {
  return { b: { k } };
}
const s = mkh(5);
const w: { p: P } = { p: s };
const s2 = mkh(6);
w.p = s2;
class C {
  m(o: P): number {
    return o.b.k;
  }
}
const s3 = mkh(7);
console.log(w.p.b.k, new C().m(s3));
