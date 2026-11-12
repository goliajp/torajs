// §26.2.3.3 — unregister removes every cell whose token is the given
// typed object, whether or not its target has died yet, and their
// cleanups never run; cells registered without that token still run.
// A typed object is also a legal token. Cleanups may run in any
// order; tr runs them at the program's exit checkpoint, after
// microtasks, bun after the forced collection below.
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  console.log("cleanup", held);
});
const tok = { t: 1 };
class Key {
  k = 0;
}
const classTok = new Key();
function scope(): number {
  const w = { n: 1 };
  fr.register(w, "dropped by token", tok);
  fr.register(w, "no token");
  const c = new Key();
  fr.register(c, "class dropped by token", classTok);
  return w.n + c.k;
}
console.log(scope());
console.log(fr.unregister(tok), fr.unregister(classTok), fr.unregister(tok));
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
