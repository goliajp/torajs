// §26.2.3.2 — an object literal held by a typed binding is a legal
// target, and once nothing references it the registry's cleanup
// callback runs for it like for any other object: a literal whose
// type was inferred, one under a declared object type, and the
// elements of a typed array of literals. Cleanups may run in any
// order; tr runs them at the program's exit checkpoint, after
// microtasks, bun after the forced collection below.
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 4) console.log("cleanup", seen.sort().join(", "));
});
function scope(): number {
  const w = { n: 2 };
  fr.register(w, "inferred");
  const v: { n: number; s: string } = { n: 3, s: "x" };
  fr.register(v, "declared");
  return w.n + v.n;
}
function elements(): number {
  const xs: { k: number }[] = [{ k: 1 }, { k: 2 }];
  fr.register(xs[0], "element 0");
  fr.register(xs[1], "element 1");
  return xs.length;
}
console.log(scope(), elements());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
