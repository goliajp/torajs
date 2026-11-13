// §26.2.3.2 — a function is an object and a legal target: a closure
// over a local, and an arrow that captures nothing, made fresh on each
// call, have their cleanups run once nothing references them. Cleanups
// may run in any order; tr runs them at the program's exit checkpoint,
// after microtasks, bun after the forced collection below.
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 2) console.log("cleanup", seen.sort().join(", "));
});
function make(n: number): () => number {
  return () => n;
}
function scope(): number {
  const f = make(3);
  fr.register(f, "closure");
  const g = (x: number): number => x + 1;
  fr.register(g, "arrow");
  return f() + g(1);
}
console.log(scope());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
