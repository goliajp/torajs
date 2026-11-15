// A captured, written let of type `any` keeps a NaN-boxed value in its
// capture box: an object closing a ring through the box on some
// iterations, a number on others. A collection walks the box to the
// object and past the number, and a box that loses one of its holders
// is still offered to the collector.

function round(n: number): string {
  const live: any[] = [];
  let made = 0;
  for (let k = 0; k < n; k++) {
    let x: any = { id: k, cbs: [] };
    x.cbs.push(() => x.id);
    x.cbs.push(() => (typeof x === "number" ? x : x.id * 2));
    if (k % 3 === 0) live.push(x);
    if (k % 3 === 1) {
      const g = x.cbs[1];
      x = k;
      made += g();
    }
  }
  Bun.gc(true);
  let sum = 0;
  for (const e of live) for (const cb of e.cbs) sum += cb();
  const kept = live.length;
  live.length = 0;
  Bun.gc(true);
  return sum + " " + made + " " + kept;
}

console.log(round(3));
console.log(round(100000));
