// the value an await reads out of a settled promise is the await's own:
// kept in a binding, stored into an array, read again, discarded, or read
// through a member, it stays intact and is released once
type Pt = {
  x: number;
  tag: string;
};

function mkStr(i: number): Promise<string> {
  return Promise.resolve("s" + i + "-" + "ab".repeat(3));
}

function mkPt(i: number): Promise<Pt> {
  return Promise.resolve({ x: i, tag: "p" + i });
}

function mkArr(i: number): Promise<number[]> {
  return Promise.resolve([i, i * 2, i * 3]);
}

function mkAny(i: number): any {
  return Promise.resolve({ k: "a" + i });
}

async function mkAsync(i: number): Promise<string> {
  return "f" + i;
}

async function inFrame(): Promise<void> {
  const kept: string[] = [];
  const pts: Pt[] = [];
  for (let i = 0; i < 4; i++) {
    const s = await mkStr(i);
    kept.push(s);
    const p = await mkPt(i);
    pts.push(p);
    await mkStr(i + 10);
    const n = (await mkArr(i)).length;
    const a = await mkAny(i);
    const f = await mkAsync(i);
    console.log(s, p.x, p.tag, n, a.k, f);
  }
  console.log(kept.join(","), pts.map((p) => p.tag).join(","));
  const shared = mkStr(7);
  const first = await shared;
  const second = await shared;
  console.log(first, second, first === second);
  const big = "z".repeat(5);
  console.log((await Promise.resolve(big + 1)).length);
}

await inFrame();

const top: string[] = [];
for (let i = 0; i < 3; i++) {
  const s = await mkStr(i);
  top.push(s);
  const p = await mkPt(i);
  const a = await mkAny(i);
  console.log(s, p.tag, a.k, (await mkArr(i))[2]);
}
console.log(top.join("|"));
const once = mkPt(9);
const u = await once;
const w = await once;
console.log(u.tag, w.tag, u === w);
