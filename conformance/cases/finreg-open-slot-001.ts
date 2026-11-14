// §26.2.3.2 / §9.13 — a cell that reached a typed slot through `any`
// is still released by everything it holds, whatever the slot's type
// says of its layout: a Map's value read back as a narrower shape, an
// unrelated class's instance cast through `any`, a class instance read
// as an interface that orders its members otherwise, an element of an
// array filled through `any`, an object `Object.defineProperty` gave
// an accessor, an element pushed through `any` and popped as a
// narrower shape, and an awaited value. Each one's cleanup runs once
// nothing reaches it. Cleanups may run in any order; tr runs them at
// the program's exit checkpoint, bun after the forced collection.
class Leaf {
  n: number;
  constructor(n: number) {
    this.n = n;
  }
}
class Held {
  k: number;
  constructor(k: number) {
    this.k = k;
  }
}
class Ring {
  n: number;
  other: Ring | null = null;
  held: Held | null = null;
  constructor(n: number) {
    this.n = n;
  }
}
interface Pair {
  a: number;
  b: number;
}
class Swapped {
  b: number;
  a: number;
  held: Held | null = null;
  constructor(a: number, b: number) {
    this.b = b;
    this.a = a;
  }
}
type Narrow = { n: number };
type Wide = { n: number; self: Wide | null; held: Held | null };
const seen: string[] = [];
const fr = new FinalizationRegistry((held: string) => {
  seen.push(held);
  if (seen.length === 12) console.log("cleanup", seen.sort().join(", "));
});
function held(n: number, what: string): Held {
  const h = new Held(n);
  fr.register(h, "held by " + what);
  return h;
}
function ring(n: number, what: string): Ring {
  const a = new Ring(n);
  const b = new Ring(n + 1);
  a.other = b;
  b.other = a;
  a.held = held(n, what);
  fr.register(a, what);
  return a;
}
function mapValue(n: number): number {
  const m = new Map<string, Narrow>();
  const w: Wide = { n, self: null, held: held(n, "a map value") };
  w.self = w;
  fr.register(w, "a map value");
  m.set("w", w);
  const back: Narrow | undefined = m.get("w");
  return back === undefined ? 0 : back.n;
}
function cast(n: number): number {
  const through: any = ring(n, "a cast");
  const leaf: Leaf = through as Leaf;
  return leaf.n;
}
function reordered(n: number): number {
  const s = new Swapped(n, n + 1);
  s.held = held(n, "an interface slot");
  const through: any = s;
  const p: Pair = through as Pair;
  return p.a + p.b;
}
function elems(n: number): number {
  const through: any[] = [ring(n, "an element"), new Leaf(n + 1)];
  const xs: Leaf[] = through as Leaf[];
  return xs[0].n + xs[1].n;
}
function accessor(n: number): number {
  const o: any = { n };
  o.held = held(n, "an accessor's object");
  Object.defineProperty(o, "twice", {
    get() {
      return n * 2;
    },
  });
  const t: Narrow = o as Narrow;
  return t === null ? 0 : n;
}
function wide(n: number, what: string): Wide {
  const w: Wide = { n, self: null, held: held(n, what) };
  fr.register(w, what);
  return w;
}
function popped(n: number): number {
  const xs: Narrow[] = [];
  const through: any = xs;
  through.push(wide(n, "a popped element"));
  const x: Narrow | undefined = xs.pop();
  return x === undefined ? 0 : x.n;
}
async function later(n: number): Promise<Narrow> {
  return wide(n, "an awaited value");
}
async function awaited(n: number): Promise<number> {
  const x: Narrow = await later(n);
  return x.n;
}
async function run(): Promise<number> {
  const sync = mapValue(1) + cast(2) + reordered(3) + elems(5) + accessor(7) + popped(9);
  return sync + (await awaited(11));
}
run().then((sum) => {
  console.log(sum);
  Bun.gc(true);
});
console.log("sync end");
