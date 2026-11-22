// A typed array held by a container that stores values of any kind
// can be written from that side with another kind of value. Every
// typed alias must read those writes back as they were written.
const k: string = process.argv.length > 99 ? "q" : "c";
const base: number[] = [1, 2, 3];

function show(label: string, n: any[]) {
  const kinds: string[] = [];
  for (const v of n) kinds.push(typeof v);
  console.log(label, JSON.stringify(n), kinds.join(","), n.length);
}

function main() {
  const s1: string[] = [];
  const m1 = new Map<string, any>();
  m1.set(k, s1);
  m1.get(k)[0] = { z: 1 };
  show("map-unann", s1);

  const s2: number[] = [1];
  let m2;
  m2 = new Map<string, any>();
  m2.set(k, s2);
  m2.get(k).push("x");
  show("map-late", s2);

  const s3: number[][] = [[1]];
  const set = new Set<any>();
  set.add(s3);
  for (const v of set) v.push([]);
  s3[1].push(5);
  s3[1].push(2.5);
  console.log("set-nested", s3[1][0] + s3[1][1], JSON.stringify(s3));

  const s4: string[] = ["a"];
  const r: Record<string, any> = {};
  r[k] = s4;
  r[k].push(7);
  show("record", s4);

  const o: { f: number[] } = { f: [] };
  Object.assign(o, { f: base.map((x) => x * 1.5) });
  const u5: any = o.f;
  u5.push("s");
  show("assign", o.f);

  const p = { f: base.map((x) => x * 2) };
  const q: any = { ...p };
  q.f.push("t");
  show("spread", p.f);

  const s6: number[] = [4];
  try {
    throw s6;
  } catch (e) {
    (e as any).push("thrown");
  }
  show("throw", s6);
}
main();
