// A const whose initializer builds a closure that reads the const
// itself: the closure's env holds the binding's capture box, the box
// holds the object, and the object holds the closure. A second closure
// over the same box adds another holder. Each ring is unreachable once
// the loop moves on, and a collection run in the middle must neither
// free the live rings nor leave the dead ones behind.

type Ev = { id: number; cbs: (() => number)[] };

function make(live: Ev[], id: number, cb: () => number): Ev {
  const e: Ev = { id: id, cbs: [cb] };
  live.push(e);
  return e;
}

function round(n: number): string {
  const live: Ev[] = [];
  for (let k = 0; k < n; k++) {
    const x = make(live, k, () => x.id);
    x.cbs.push(() => x.id * 2);
  }
  Bun.gc(true);
  let sum = 0;
  for (const e of live) for (const cb of e.cbs) sum += cb();
  const kept = live.length;
  live.length = 0;
  Bun.gc(true);
  return sum + " " + kept;
}

console.log(round(3));
console.log(round(100000));
