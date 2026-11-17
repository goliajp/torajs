// Awaiting a number that is no promise hands the number itself back
// (PromiseResolve of a non-thenable), so an out-of-range element read
// that answered `undefined` still answers `undefined` after the await:
// printed, through `typeof`, `===`, `??`, a template, `String`, an
// `any` slot, JSON, a field, destructuring and the value-transparent
// wrappers. In-range reads and arithmetic keep their numbers.
const ints: number[] = [];
for (let i = 0; i < 3; i++) ints.push(i);
const xs: number[] = [];
for (let i = 0; i < 3; i++) xs.push(i + 0.5);
const lit = [1, 2, 3];
const es: number[] = [];
for (let i = 0; i < 0; i++) es.push(i);

async function bindings(): Promise<void> {
  const a = await ints[10];
  const b = await xs[10];
  const c = await lit[10];
  console.log("bind", a, b, c);
  console.log("arg", await xs[10]);
}

async function consumers(): Promise<void> {
  const o = { v: await xs[10] };
  console.log("field", o.v, typeof o.v);
  const y = await xs[10];
  console.log("use", typeof y, y === undefined, y ?? 7, `${y}`, String(y), y + 1);
}

async function misses(): Promise<void> {
  const a = await es.pop();
  const b = await xs.at(10);
  const c = await xs.find((x) => x > 9);
  const d = await await xs[10];
  console.log("miss", a, b, c, d);
  const e = await xs[1];
  const f = await 5;
  const g = (await xs[10]) + 1;
  console.log("live", e, f, g);
}

async function anyBox(): Promise<void> {
  const a: any = await xs[10];
  const arr: any[] = [await xs[10]];
  console.log("any", a, arr[0], JSON.stringify({ k: await xs[10] }));
}

async function typed(i: number): Promise<void> {
  const y: number = await xs[i];
  console.log("typed", y);
}

async function wrappers(): Promise<void> {
  const c = xs.length > 1;
  const y = await (c ? xs[10] : 1);
  const z = await (xs[10] as number);
  console.log("wrap", y, z);
  let r = 1.5;
  r = await xs[10];
  console.log("reassign", r);
  const [p] = [await xs[10]];
  const { v } = { v: await xs[10] };
  console.log("destructure", p, v, typeof p, typeof v);
}

async function control(): Promise<void> {
  try {
    const y = await xs[10];
    console.log("try", y, "" + y);
  } finally {
    console.log("finally");
  }
  for (const k of [1]) {
    const z = await xs[10 + k];
    console.log("loop", z);
  }
  let x: number = 1;
  x = (await xs[10]) ?? 9;
  console.log("nullish", x);
  const q = await (0, xs[10]);
  console.log("comma", q);
}

async function main(): Promise<void> {
  await bindings();
  await consumers();
  await misses();
  await anyBox();
  await typed(10);
  await typed(1);
  await wrappers();
  await control();
}
main();
