// The five shapes of an object whose `b` is `any` by a function's
// return type stored where `P` (a type alias) is expected: an annotated
// binding, a declared return, array elements, a binding through a
// local, and a literal's field, a field write and a method argument.
type P = { b: { k: number } };
function mkh(k: number): { b: any } {
  return { b: { k } };
}
const q14: P = mkh(1);
function f15(): P {
  return mkh(2);
}
const xs: P[] = [mkh(3), mkh(4)];
xs.push(mkh(5));
xs.unshift(mkh(6));
xs[1] = mkh(7);
const t = mkh(8);
const s1: P = t;
const t2 = mkh(9);
const w: { p: P } = { p: t2 };
w.p = mkh(10);
class C {
  m(o: P): number {
    return o.b.k;
  }
}
console.log(q14.b.k, f15().b.k, xs.map((x) => x.b.k).join(","));
console.log(s1.b.k, s1 === t, w.p.b.k, new C().m(mkh(12)));
let sum = 0;
for (const x of xs) sum += x.b.k;
console.log(sum, JSON.stringify(xs[0]), Object.keys(w.p.b).join(","));
