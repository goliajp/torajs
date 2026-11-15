// The object in a captured, written let's capture box is also held
// from outside the ring (an array keeps it). A collection that finds
// the closure's env and the box dead must not cut the box's value
// word out from under a box that is still live: reading the binding
// through the closure afterwards answers the object, never 0.

type Ev = { id: number; cbs: (() => number)[] };

function round(n: number, spare: Ev): string {
  const live: Ev[] = [];
  const fns: (() => number)[] = [];
  for (let k = 0; k < n; k++) {
    let x: Ev = { id: k + 1, cbs: [] };
    const f = () => x.id;
    x.cbs.push(f);
    live.push(x);
    if (k % 2 === 0) fns.push(f);
    if (k < 0) x = spare;
  }
  Bun.gc(true);
  let viaObj = 0;
  for (const e of live) viaObj += e.cbs[0]();
  let viaFn = 0;
  for (const f of fns) viaFn += f();
  const kept = live.length;
  live.length = 0;
  Bun.gc(true);
  let after = 0;
  for (const f of fns) after += f();
  return viaObj + " " + viaFn + " " + after + " " + kept;
}

const spare: Ev = { id: -1, cbs: [] };
console.log(round(3, spare));
console.log(round(100000, spare));
