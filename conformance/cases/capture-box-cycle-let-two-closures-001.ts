// A let that is reassigned and captured by two closures lives in one
// capture box both envs share. The object in the box holds both
// closures, so box, object and envs form a ring with two edges into
// the box. A collection must count the box's one reference to the
// object once, however many envs hold the box.

type Ev = { id: number; cbs: (() => number)[] };

function round(n: number, spare: Ev): string {
  const live: Ev[] = [];
  for (let k = 0; k < n; k++) {
    let x: Ev = { id: k, cbs: [] };
    live.push(x);
    x.cbs.push(() => x.id);
    x.cbs.push(() => x.id * 2);
    if (k < 0) x = spare;
  }
  Bun.gc(true);
  let sum = 0;
  for (const e of live) for (const cb of e.cbs) sum += cb();
  const kept = live.length;
  live.length = 0;
  Bun.gc(true);
  return sum + " " + kept;
}

const spare: Ev = { id: -1, cbs: [] };
console.log(round(3, spare));
console.log(round(100000, spare));
