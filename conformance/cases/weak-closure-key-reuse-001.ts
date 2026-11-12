// §24.3 / §26.1 — a closure is an object, a legal WeakMap key and
// WeakRef target. Once nothing references it, a fresh closure made
// afterwards (which may reuse the dead one's memory) is a different
// object: the WeakMap does not have it, and once the old one is
// collected the WeakRef derefs to undefined.
const wm = new WeakMap<object, string>();
const refs: WeakRef<() => number>[] = [];
function make(n: number): () => number {
  return () => n;
}
function scope(): number {
  const f = make(3);
  wm.set(f, "old");
  refs.push(new WeakRef(f));
  return f();
}
function fresh(): boolean {
  const g = make(4);
  const had = wm.has(g);
  wm.set(g, "new");
  return had;
}
console.log(scope());
console.log("fresh has", fresh(), fresh());
setTimeout(() => {
  Bun.gc(true);
  console.log("deref", refs[0].deref());
}, 0);
