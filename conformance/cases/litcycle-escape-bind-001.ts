// Class instances and object literals (mutually referencing pairs, a
// literal linked list, a literal with an expando property) leave their
// holder through destructuring (object, array, rest, parameters),
// closure capture and Map / Set; the holder dies, and fields, methods
// and identity read back through `any` stay correct.

class P {
  constructor(public id: number) {}
  hi(s: string): string {
    return s + this.id;
  }
}
type Node = {
  v: number;
  next: Node | null;
};

function chain(n: number): Node {
  let head: Node | null = null;
  for (let i = n; i >= 1; i--) head = { v: i, next: head };
  return head!;
}
function sum(x: any): number {
  let t = 0;
  while (x !== null) {
    t += x.v;
    x = x.next;
  }
  return t;
}
function pair(): any {
  const a: any = { name: "a", peer: null };
  const b: any = { name: "b", peer: a };
  a.peer = b;
  return a;
}
function expando(k: number) {
  const e = { k: k };
  (e as any).tag = "ex" + k;
  return e;
}
function churn(): number {
  let t = 0;
  for (let i = 0; i < 200; i++) {
    const q = new P(-i);
    const l = { v: -i, next: null };
    t += q.id + l.v;
  }
  return t;
}
function holder(i: number) {
  const p = new P(i);
  return { a: p, b: expando(i + 1), c: pair(), d: chain(i + 2), e: p };
}
function show(tag: string, a: any, b: any, c: any, d: any) {
  churn();
  console.log(tag, a.hi("p"), b.k, b.tag, c.peer.peer === c, c.peer.name, sum(d));
}

const { a, b, c, d, e } = holder(1);
show("obj", a, b, c, d);
console.log("obj-id", (a as any) === (e as any));
const { a: a2, ...others } = holder(2);
const ro: any = others;
show("obj-rest", a2, ro.b, ro.c, ro.d);
console.log("obj-rest-id", ro.e === (a2 as any));

function arr(i: number): any[] {
  return [new P(i), expando(i), pair(), chain(i)];
}
const [x0, x1, x2, x3] = arr(3);
show("arr", x0, x1, x2, x3);
const [first, ...rest] = arr(4);
show("arr-rest", first, rest[0], rest[1], rest[2]);
const [, , skipped] = arr(5);
churn();
console.log("arr-hole", skipped.peer.name);

function param({ a, b, c, d }: { a: P; b: any; c: any; d: Node }): string {
  const w: any = a;
  churn();
  return w.hi("q") + "," + b.k + "," + c.peer.name + "," + sum(d);
}
console.log("param-obj", param(holder(6)));
function paramArr([p, q]: any[]): string {
  churn();
  return p.hi("r") + "," + q.tag;
}
console.log("param-arr", paramArr(arr(7)));

function mkClosure(i: number): () => string {
  const p = new P(i);
  const ex = expando(i);
  const pr = pair();
  const l = chain(3);
  return () => {
    const w: any = p;
    const z: any = ex;
    return w.hi("c") + "," + z.tag + "," + pr.peer.name + "," + sum(l);
  };
}
const fns = [mkClosure(8), mkClosure(9)];
churn();
console.log("closure", fns[0](), fns[1]());
let later: () => boolean;
{
  const p = new P(10);
  const q = p;
  later = () => (p as any) === (q as any) && (p as any).hi("k") === "k10";
}
churn();
console.log("closure-id", later());

function mkMap(): Map<string, any> {
  const m = new Map<string, any>();
  const p = new P(11);
  m.set("p", p).set("e", expando(12)).set("c", pair()).set("d", chain(4)).set("p2", p);
  return m;
}
const m = mkMap();
show("map", m.get("p"), m.get("e"), m.get("c"), m.get("d"));
console.log("map-id", m.get("p") === m.get("p2"));
const held: any = m.get("e");
m.delete("e");
m.clear();
churn();
console.log("map-deleted", held.k, held.tag, m.size);

function mkSet(): Set<any> {
  const s = new Set<any>();
  s.add(new P(13)).add(expando(14)).add(pair()).add(chain(5));
  return s;
}
const s = mkSet();
const sv = [...s];
show("set", sv[0], sv[1], sv[2], sv[3]);
const sheld: any = sv[0];
s.delete(sheld);
sv.length = 0;
churn();
console.log("set-deleted", sheld.hi("d"), s.size, s.has(sheld));
