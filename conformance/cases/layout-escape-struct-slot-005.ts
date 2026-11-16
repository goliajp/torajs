// Identity through every shape: a write through either name is seen
// through the other, both ways, for the object and for the object its
// field holds.
type P = { b: { k: number } };
const e = { k: 1 };
function mkh(): { b: any } {
  return { b: e };
}
const h = mkh();
const q: P = h;
q.b.k = 2;
console.log(e.k, h.b.k, q.b === h.b, q === h);
h.b.k = 3;
console.log(q.b.k);
const e2 = { k: 4 };
h.b = e2;
console.log(q.b.k, q.b === e2);
q.b = { k: 5 };
console.log(h.b.k, h.b === q.b);
function ret(): P {
  return h;
}
console.log(ret() === h, ret().b.k);
const w: { p: P } = { p: h };
w.p.b.k = 6;
console.log(h.b.k, w.p === h);
