// A collection runs while the frame that declared a captured, written
// let is still running: the closure's env and the object form a ring
// through the binding's capture box, but the frame holds the box too.
// The object must survive with its value intact, and the allocations
// right after the collection must not land on top of it.

type Node = { v: number; fs: (() => number)[] };

function t(seed: number, spare: Node): number {
  let x: Node = { v: seed, fs: [] };
  x.fs.push(() => x.v);
  if (seed < 0) x = spare;
  Bun.gc(true);
  const filler: Node[] = [];
  for (let i = 0; i < 64; i++) filler.push({ v: -1, fs: [] });
  return x.v + x.fs[0]() + filler.length;
}

const spare: Node = { v: 0, fs: [] };
let sum = 0;
for (let i = 0; i < 3; i++) sum += t(i, spare);
console.log(sum);
let sum2 = 0;
for (let i = 0; i < 100000; i++) {
  if (i % 1000 === 0) sum2 += t(i, spare);
  else {
    let y: Node = { v: i, fs: [] };
    y.fs.push(() => y.v);
    if (i < 0) y = spare;
    sum2 += y.fs[0]() & 1;
  }
}
console.log(sum2);
