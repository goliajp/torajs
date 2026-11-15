// A generator, and an async generator, whose body has a captured,
// written binding holding an object that keeps the closure over it:
// a ring through the binding's capture box that the suspended
// generator holds. Generators left half-run, run to the end, and
// returned early are all released, with a collection in between.

type Ev = { id: number; cbs: (() => number)[] };

function make(id: number): Ev {
  return { id: id, cbs: [] };
}

function* gen(k: number): Generator<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  yield x.cbs[0]();
  x = make(k + 1);
  x.cbs.push(() => x.id * 2);
  yield x.cbs[0]();
}

async function* agen(k: number): AsyncGenerator<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  yield x.cbs[0]();
  await null;
  x = make(k + 2);
  x.cbs.push(() => x.id);
  yield x.cbs[0]();
}

async function round(n: number): Promise<string> {
  let sum = 0;
  const held: any[] = [];
  for (let k = 0; k < n; k++) {
    const g = gen(k);
    sum += g.next().value;
    if (k % 3 === 0) held.push(g);
    else if (k % 3 === 1) for (const v of g) sum += v;
    else g.return(0);
  }
  Bun.gc(true);
  for (const g of held) sum += g.next().value;
  held.length = 0;
  let asum = 0;
  for (let k = 0; k < n; k++) {
    const a = agen(k);
    asum += (await a.next()).value;
    if (k % 2 === 0) for await (const v of a) asum += v;
  }
  Bun.gc(true);
  return sum + " " + asum;
}

async function both(): Promise<void> {
  console.log(await round(3));
  console.log(await round(100000));
}

both();
