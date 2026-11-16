// Neighbours of an await of a plain number that already answered
// right: `for await` over element reads, a `Map` miss, a push of an
// awaited miss, an awaited `Promise<number>` call, a program with a
// field named `value`, and awaited string, boolean and object misses,
// read in place and through string and object parameters.
const xs: number[] = [];
for (let i = 0; i < 3; i++) xs.push(i + 0.5);
const ss: string[] = [];
for (let i = 0; i < 3; i++) ss.push("s" + i);
const bs: boolean[] = [];
for (let i = 0; i < 3; i++) bs.push(i > 1);
const os: { a: number }[] = [];
for (let i = 0; i < 3; i++) os.push({ a: i + 0.5 });
const m = new Map<string, number>();
m.set("a", 1.5);
const holder = { value: xs[10] };

async function ret(): Promise<number> {
  return await xs[10];
}

function gs(p: string): void {
  console.log("strparam", p, typeof p);
}

class OS {
  m(p: string) {
    console.log("strmethod", p, typeof p, p === undefined);
  }
}

class OO {
  m(p: { a: number }) {
    console.log("objmethod", typeof p, p === undefined, p?.a);
  }
}

async function main(): Promise<void> {
  for await (const v of [xs[10], xs[1]]) console.log("forawait", v, typeof v);
  console.log("map", await m.get("z"));
  const ys: number[] = [];
  ys.push(await xs[10]);
  console.log("push", ys[0], ys.length);
  console.log("ret", await ret());
  const y = await 2.5;
  const z = await xs[1];
  console.log("valuefield", y, z, holder.value);
  const s = await ss[10];
  console.log("str", s, typeof s, s === undefined);
  const b = await bs[10];
  console.log("bool", b, typeof b, b === undefined);
  const o = await os[10];
  console.log("obj", o, typeof o, o === undefined);
  gs(await ss[10]);
  const os1 = new OS();
  os1.m(await ss[10]);
  os1.m(await ss[1]);
  new OO().m(await os[10]);
}
main();
