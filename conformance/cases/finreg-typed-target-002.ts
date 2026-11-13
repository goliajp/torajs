// §26.2.3.2 — a class instance held by a typed binding, and the
// elements of a typed array of instances, are targets whose cleanup
// runs once nothing references them; an instance still referenced at
// the end gets no cleanup. Cleanups may run in any order; tr runs
// them at the program's exit checkpoint, after microtasks, bun after
// the forced collection below.
class Point {
  x: number;
  y: number;
  constructor(x: number, y: number) {
    this.x = x;
    this.y = y;
  }
}
class Named {
  name: string;
  constructor(name: string) {
    this.name = name;
  }
}
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 4) console.log("cleanup", seen.sort().join(", "));
});
const kept = new Point(9, 9);
fr.register(kept, "kept");
function scope(): number {
  const p = new Point(1, 2);
  fr.register(p, "point");
  const n = new Named("n");
  fr.register(n, "named");
  const ps: Point[] = [new Point(3, 4), new Point(5, 6)];
  fr.register(ps[0], "point element 0");
  fr.register(ps[1], "point element 1");
  return p.x + n.name.length + ps.length;
}
console.log(scope());
Bun.gc(true);
Promise.resolve().then(() => console.log("microtask"));
console.log("sync end", kept.x);
