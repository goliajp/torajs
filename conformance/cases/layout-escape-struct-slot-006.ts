// The five shapes holding an object of another layout under `b`: a
// field it lacks reads `undefined`, a write adds it to that object, and
// the object keeps its own keys and identity.
type P = { b: { k: number } };
function mkh(): { b: any } {
  return { b: { z: 1 } };
}
function show(q: P): void {
  console.log(q.b.k, typeof q.b.k);
  q.b.k = 3;
  console.log(q.b.k, JSON.stringify(q.b));
}
const q14: P = mkh();
show(q14);
function f15(): P {
  return mkh();
}
show(f15());
const xs: P[] = [mkh()];
xs.push(mkh());
show(xs[0]);
show(xs[1]);
const t = mkh();
const s1: P = t;
console.log(s1.b.k);
s1.b.k = 3;
console.log(JSON.stringify(t), s1 === t);
const t2 = mkh();
const w: { p: P } = { p: t2 };
console.log(w.p.b.k, w.p === t2);
w.p.b.k = 4;
console.log(JSON.stringify(t2.b));
