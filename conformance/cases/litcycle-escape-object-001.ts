// Class instances and object literals (mutually referencing pairs, a
// literal linked list, a literal with an expando property) leave their
// holder through Object.values / Object.entries / Object.assign / object
// spread / array spread; the holder dies, and fields, methods and
// identity read back through `any` stay correct.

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
type Pr = {
  name: string;
  peer: Pr | null;
};
function pair(): Pr {
  const a: Pr = { name: "a", peer: null };
  const b: Pr = { name: "b", peer: a };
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
function showObj(tag: string, o: any) {
  churn();
  console.log(tag, o.a.hi("p"), o.b.k, o.b.tag, o.c.peer.peer === o.c, o.c.peer.name, sum(o.d), o.a === o.e);
}

function values(): any[] {
  return Object.values(holder(1));
}
const vs = values();
churn();
console.log("values", vs.length, vs[0].hi("v"), vs[1].tag, vs[2].peer.name, sum(vs[3]), vs[0] === vs[4]);
for (const v of Object.values(holder(2))) {
  const w: any = v;
  churn();
  console.log("values-loop", typeof w.hi === "function" ? w.hi("l") : w.k ?? w.name ?? w.v);
}

// the holder is a temporary that dies once the entries exist
const es: any[] = Object.entries(holder(3));
churn();
console.log("entries", es.length, es[0][0], es[0][1].hi("e"), es[1][1].tag, es[2][1].peer.peer === es[2][1], sum(es[3][1]));

function assigned(): any {
  const t: any = {};
  Object.assign(t, holder(4));
  return t;
}
showObj("assign", assigned());
function assignedFresh(): any {
  return Object.assign({}, holder(5), { extra: new P(50) });
}
const af = assignedFresh();
showObj("assign2", af);
console.log("assign2-extra", af.extra.hi("x"));

function spreadObj(): any {
  const h = holder(6);
  return { ...h, z: 1 };
}
showObj("spread", spreadObj());
function spreadOver(): any {
  const h = holder(7);
  const s = { ...h };
  s.a = new P(70);
  return s;
}
const so = spreadOver();
showObj("spread-over", so);

function spreadArr(): any[] {
  const src = [new P(8), new P(9)];
  const lits: any[] = [expando(10), pair()];
  return [...src, ...lits, chain(3)];
}
const sa = spreadArr();
churn();
console.log("arr-spread", sa[0].hi("s"), sa[1].hi("s"), sa[2].tag, sa[3].peer.name, sum(sa[4]));

function spreadValues(): any[] {
  return [...Object.values(holder(11))];
}
const sv = spreadValues();
churn();
console.log("values-spread", sv[0].hi("w"), sv[1].k, sv[2].peer.peer === sv[2], sum(sv[3]));

// a literal whose fields are literals, released while its values live
let kept: any[] = [];
for (let i = 0; i < 3; i++) {
  const lit = { x: { n: i }, y: { n: i * 10 }, p: new P(i) };
  kept = Object.values(lit);
}
churn();
console.log("loop-values", kept[0].n, kept[1].n, kept[2].hi("i"));
