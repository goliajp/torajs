// The object in a captured, written let's capture box is held by
// nothing but the box, and two closures over the binding sit inside
// the object. Every ring is garbage the moment its iteration ends;
// collections run along the way must reclaim them all, not just
// survive them (peak memory is checked on the built program).

type Ev = { id: number; cbs: (() => number)[] };

function round(n: number, spare: Ev): number {
  let made = 0;
  for (let k = 0; k < n; k++) {
    let x: Ev = { id: k, cbs: [] };
    x.cbs.push(() => x.id);
    x.cbs.push(() => x.id * 2);
    made += x.cbs[1]() - x.cbs[0]() === k ? 1 : 0;
    if (k < 0) x = spare;
    if (k % 25000 === 0) Bun.gc(true);
  }
  Bun.gc(true);
  return made;
}

const spare: Ev = { id: -1, cbs: [] };
console.log(round(3, spare));
console.log(round(100000, spare));
