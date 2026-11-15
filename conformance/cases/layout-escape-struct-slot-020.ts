// exit-code: 1
//
// An object type with a nested object field `b`, holding a value whose
// `b` is the number 5 (cast to it, pushed into an array of it, yielded
// by a generator of it). tr reads such a field by name and casts what
// it holds into the field's type, so a read that needs `b` as an object
// raises a TypeError: `typeof q.b` in a fn whose parameter is of the
// object type, `q.b.k`. This is the deviation the layout-escape RFC
// (§8) settles on for now; bun does not throw, it answers `number` and
// `undefined`. The output is pinned beside this file.
//
// What the case holds tr to: the raise is a TypeError a `try` around
// the call catches, never a value the fn did not compute, and the one
// left uncaught ends the program with 1.
type P = { b: { k: number } };
function mkh(): { b: any } { return { b: 5 }; }
function show(q: P): string { return typeof q.b; }
function deep(q: P): number { return q.b.k; }
const q = mkh() as P;
try {
  console.log(show(q));
} catch (e) {
  console.log("cast", e instanceof TypeError);
}
try {
  console.log(deep(mkh() as P));
} catch (e) {
  console.log("cast deep", e instanceof TypeError);
}
const n: any = 5;
const xs: P[] = [];
xs.push({ b: n });
try {
  console.log(xs.map((y) => typeof y.b).join(","));
} catch (e) {
  console.log("push", e instanceof TypeError);
}
function* g(): Generator<P> { yield mkh(); }
try {
  for (const y of g()) console.log(y.b.k);
} catch (e) {
  console.log("yield", e instanceof TypeError);
}
console.log("uncaught next");
console.log(show(q));
console.log("not reached");
