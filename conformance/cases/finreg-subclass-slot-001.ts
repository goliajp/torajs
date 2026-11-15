// §26.2.3.2 / §9.13 — a cell held in a slot typed as a narrower layout
// is still released by everything it holds: a subclass instance in a
// base-typed slot (the base class holding only numbers), alone, on a
// cycle, or as an array element, and an object literal in a slot typed
// with fewer fields. Each one's cleanup runs once nothing reaches it.
// Cleanups may run in any order; tr runs them at the program's exit
// checkpoint, after microtasks, bun after the forced collection.
class Base {
  n: number;
  constructor(n: number) {
    this.n = n;
  }
}
class Held {
  k: number;
  constructor(k: number) {
    this.k = k;
  }
}
class Wide extends Base {
  other: Wide | null = null;
  held: Held | null = null;
  constructor(n: number) {
    super(n);
  }
}
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 5) console.log("cleanup", seen.sort().join(", "));
});
function child(n: number): Base {
  const w = new Wide(n);
  const h = new Held(n);
  w.held = h;
  fr.register(h, "held by a base slot");
  return w;
}
function ring(n: number): Base {
  const a = new Wide(n);
  const b = new Wide(n + 1);
  a.other = b;
  b.other = a;
  fr.register(a, "ring a");
  fr.register(b, "ring b");
  return a;
}
function elems(n: number): number {
  const w = new Wide(n);
  w.other = w;
  fr.register(w, "array element");
  const xs: Base[] = [w, new Base(n + 1)];
  return xs[0].n + xs[1].n;
}
function literal(n: number): { n: number } {
  const o: { n: number; self: { n: number } | null } = { n, self: null };
  o.self = o;
  fr.register(o, "literal");
  return o;
}
function run(): number {
  const c: Base = child(1);
  const r: Base = ring(2);
  const l: { n: number } = literal(4);
  return c.n + r.n + elems(3) + l.n;
}
console.log(run());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end");
