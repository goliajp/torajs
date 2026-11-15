// An async function waits on a promise whose executor keeps the
// resolve function in a captured, written binding of the waiting
// function: the frame holds the binding's capture box, the box holds
// the resolve function, the resolve function its promise, and the
// promise the frame waiting on it. Nothing outside the ring holds any
// of it, so the collector frees the frame while it waits there, and
// the frame releases its box once. One ring in three is settled later
// through a kept resolve function and finishes normally.

type Box = { r: any };

let done = 0;
let parked = 0;
const keep: Box[] = [];

async function wait(k: number): Promise<number> {
  let resolveIt: any = null;
  const peek = () => resolveIt;
  const p = new Promise<number>((r) => {
    resolveIt = r;
    parked++;
    if (k % 3 === 0) keep.push({ r: peek() });
  });
  const v = await p;
  done++;
  return v + k;
}

// The same ring around a function that waits inside a `finally` with
// a throw kept aside and two boxes: the collected frame releases the
// kept throw and each box once.
async function waitAside(k: number): Promise<void> {
  let resolveIt: any = null;
  let extra: any = { k: k };
  const peek = () => (extra === null ? null : resolveIt);
  try {
    throw new Error("kept aside " + k);
  } finally {
    const p = new Promise<number>((r) => {
      resolveIt = r;
      extra = { k: k + 1 };
    });
    await p;
    parked += peek() === null ? 0 : 1;
  }
}

async function main(n: number): Promise<string> {
  done = 0;
  parked = 0;
  for (let k = 0; k < n; k++) {
    wait(k);
    waitAside(k).catch(() => {});
  }
  for (let i = 0; i < 4; i++) await null;
  Bun.gc(true);
  for (const b of keep) b.r(1);
  keep.length = 0;
  for (let i = 0; i < 4; i++) await null;
  Bun.gc(true);
  return parked + " " + done;
}

async function both(): Promise<void> {
  console.log(await main(3));
  console.log(await main(100000));
}

both();
