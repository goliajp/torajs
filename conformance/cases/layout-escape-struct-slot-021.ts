// An object type whose field `b` holds an object of another shape (the
// value is `any` where it was made, cast to the object type). A spread
// literal of it, `{ ...q, w: 1 }`, is built by copying `q`'s own keys,
// and a function whose parameter's fields lead that literal's reads
// `b` by name; so does a spread of the receiver itself. The reads that
// would raise (a `b` holding a number, layout-escape RFC §8) are left
// out: bun answers them, tr raises a TypeError. Here every read finds
// an object and the answers match bun's, inside and outside a `try`.
// The field read by name is the object `q` holds, not a copy: `g`
// compares it with `q.b` and writes through it, then reads the write
// back through `q`.
type P = { b: { k: number } };
function mko(): { b: any } { return { b: JSON.parse('{"z":1,"k":8}') }; }
const q = mko() as P;
function g(r: { b: { k: number }; w: number }): string {
  const head = typeof r.b + " " + r.b.k + " " + r.w;
  const same = r.b === q.b;
  const old = r.b.k;
  r.b.k = 9;
  const seen = q.b.k;
  r.b.k = old;
  return head + " " + same + " " + seen;
}
function cp(r: P): string {
  const c = { ...r };
  return JSON.stringify(c);
}
function rest(r: { b: { k: number }; w: number }): string {
  const { w, ...more } = r;
  return w + " " + JSON.stringify(more);
}
console.log(g({ ...q, w: 1 }));
console.log(cp(q));
console.log(rest({ ...q, w: 2 }));
try {
  console.log(g({ ...q, w: 3 }), cp(q));
} catch (e) {
  console.log("caught", e instanceof TypeError);
}
const xs = [mko() as P, { b: { k: 4 } }];
for (const y of xs) console.log(g({ ...y, w: 5 }));
