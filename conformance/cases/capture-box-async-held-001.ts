// Async functions that wait at an await while holding capture boxes —
// a captured, written binding of their own — and are abandoned there:
// the promise they wait on is never settled and nothing else keeps
// the frame. Releasing the frame releases each box once. The shapes:
// a box made in the block of the await and one made before it; a box
// in a `try` (the abandoned frame leaves through its own exit, running
// no `finally`); a `for (let …)` iteration's box; two boxes beside a
// throw a `finally` keeps aside; a box not touched after the await;
// a `for await` over a plain iterable left by `break`.

type Ev = { id: number; cbs: (() => number)[] };

let ran = 0;
let seen = 0;
let leftFinally = 0;
const spare: Ev = { id: -1, cbs: [] };

function never(): Promise<number> {
  return new Promise<number>(() => {});
}

async function sameBlock(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  ran++;
  await never();
  x = spare;
  return x.id;
}

async function earlierBlock(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  if (k >= 0) {
    seen += x.cbs.length;
    await never();
  }
  return x.cbs[0]();
}

async function inTry(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  try {
    await never();
    x = spare;
  } finally {
    leftFinally++;
  }
  return x.id;
}

async function perIteration(k: number): Promise<number> {
  const fs: (() => number)[] = [];
  for (let i = 0; i < 2; i++) {
    fs.push(() => i + k);
    if (i === 1) await never();
  }
  return fs.length;
}

async function asideThrow(k: number): Promise<void> {
  let a: Ev = { id: k, cbs: [] };
  let b: any = { id: k + 1 };
  a.cbs.push(() => a.id + b.id);
  try {
    throw new Error("kept aside " + k);
  } finally {
    await never();
    a = spare;
    b = 0;
  }
}

async function untouchedAfter(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  seen += x.cbs[0]() === k ? 1 : 0;
  if (k < 0) x = spare;
  await never();
  return 1;
}

async function forAwaitBreak(k: number): Promise<number> {
  let x: Ev = { id: k, cbs: [] };
  x.cbs.push(() => x.id);
  let n = 0;
  for await (const v of [1, 2, 3]) {
    n += v;
    if (v === 2) break;
  }
  seen += n === 3 ? 1 : 0;
  if (k < 0) x = spare;
  await never();
  return x.id;
}

async function main(n: number): Promise<string> {
  ran = 0;
  seen = 0;
  leftFinally = 0;
  for (let k = 0; k < n; k++) {
    sameBlock(k);
    earlierBlock(k);
    inTry(k);
    perIteration(k);
    asideThrow(k).catch(() => {});
    untouchedAfter(k);
    forAwaitBreak(k);
  }
  for (let i = 0; i < 4; i++) await null;
  Bun.gc(true);
  return ran + " " + seen + " " + leftFinally;
}

async function both(): Promise<void> {
  console.log(await main(3));
  console.log(await main(100000));
}

both();
