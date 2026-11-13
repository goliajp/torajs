// §24.3 / §26.1 — an object literal that keys a WeakMap and is the
// target of a WeakRef dies once nothing else references it. A fresh
// literal made afterwards (which may reuse the dead one's memory) is
// a different object: the WeakMap does not have it, and once the old
// target is collected the WeakRef derefs to undefined.
const wm = new WeakMap<object, string>();
const refs: WeakRef<{ n: number }>[] = [];
function scope(): number {
  const k = { n: 1 };
  wm.set(k, "old");
  refs.push(new WeakRef(k));
  return k.n;
}
function fresh(): boolean {
  const k2 = { n: 2 };
  const had = wm.has(k2);
  wm.set(k2, "new");
  return had;
}
console.log(scope(), wm.has({ n: 1 }));
console.log("fresh has", fresh(), fresh());
setTimeout(() => {
  Bun.gc(true);
  console.log("deref", refs[0].deref());
}, 0);
