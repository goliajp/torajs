// A heap field of each family read by name through the run-time copy
// of a spread of a reordered class value: every builtin with a heap tag
// of its own, an instance of a class or of Error, and an object of an
// object type, each the cell the instance holds.

class B { v = 1 }
class N {
  m: Map<string, number> = new Map([["k", 1]]);
  s: Set<number> = new Set([1]);
  r: RegExp = /a/;
  t: Uint8Array = new Uint8Array([1]);
  p: Promise<number> = Promise.resolve(1);
  ws: WeakSet<B> = new WeakSet();
  wm: WeakMap<B, number> = new WeakMap();
  e: Error = new Error("n");
  dt: Date = new Date(0);
  b: B = new B();
  o: { k: number } = { k: 1 };
  y = 2;
}
class P {
  y = 3;
  o: { k: number } = { k: 4 };
  b: B = new B();
  dt: Date = new Date(1000);
  e: Error = new Error("p");
  wm: WeakMap<B, number> = new WeakMap();
  ws: WeakSet<B> = new WeakSet();
  p: Promise<number> = Promise.resolve(4);
  t: Uint8Array = new Uint8Array([4, 5]);
  r: RegExp = /b+/;
  s: Set<number> = new Set([4, 5, 6]);
  m: Map<string, number> = new Map([["k", 4]]);
}

const n: N = new P();
const o: {
  m: Map<string, number>; s: Set<number>; r: RegExp; t: Uint8Array;
  p: Promise<number>; ws: WeakSet<B>; wm: WeakMap<B, number>; e: Error;
  dt: Date; b: B; o: { k: number }; y: number;
} = n;
const d = { ...o, w: 1 };
d.ws.add(d.b);
d.wm.set(d.b, 9);
d.b.v = 6;
d.o.k = 5;
console.log(d.m.get("k"), d.s.size, d.r.test("bb"), d.t.length, d.e.message, d.dt.getTime(), d.y, d.w);
console.log(n.ws.has(n.b), n.wm.get(n.b), n.b.v, n.o.k);
console.log(d.m === n.m, d.s === n.s, d.r === n.r, d.t === n.t, d.p === n.p, d.e === n.e, d.b === n.b, d.o === n.o);
d.p.then((v) => console.log(v));
