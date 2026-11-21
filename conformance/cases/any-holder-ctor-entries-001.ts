// The arrays a Map, Set or WeakMap constructor is handed are the ones
// the container then holds; written through the container with values
// of another kind, their typed aliases read those writes back.
const k: string = process.argv.length > 99 ? "q" : "c";

function show(label: string, n: any[]) {
  const kinds: string[] = [];
  for (const v of n) kinds.push(typeof v);
  console.log(label, JSON.stringify(n), kinds.join(","), n.length);
}

const a: string[] = [];
const m: Map<string, any> = new Map<string, any>([[k, a]]);
m.get(k).push({ z: 1 });
const t1: string[] = [];
for (const v of a) t1.push(typeof v);
console.log("map", JSON.stringify(a), t1.join(","), a.length);

const b: string[] = [];
const s = new Set<any>([b]);
for (const x of s) x.push({ z: 2 });
const t2: string[] = [];
for (const v of b) t2.push(typeof v);
console.log("set", JSON.stringify(b), t2.join(","), b.length);

const c: string[] = [];
const key = { a: 1 };
const w: WeakMap<object, any> = new WeakMap<object, any>([[key, c]]);
w.get(key).push({ z: 3 });
console.log("weakmap", JSON.stringify(c), c.length);

const d: number[] = [3];
const t = new Map<string, number[]>([[k, d]]);
t.get(k)?.push(4);
show("typed", d);
