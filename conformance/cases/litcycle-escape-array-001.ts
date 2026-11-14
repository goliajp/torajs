// Class instances and object literals (mutually referencing pairs, a
// literal linked list, a literal with an expando property) flow out
// through any[] arrays while the original holder dies; fields, methods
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
// reuses freed memory so a premature release shows as a wrong value
function churn(): number {
  let t = 0;
  for (let i = 0; i < 200; i++) {
    const q = new P(-i);
    const l = { v: -i, next: null };
    t += q.id + l.v;
  }
  return t;
}
function show(tag: string, xs: any[]) {
  churn();
  console.log(tag, xs[0].hi("p"), xs[1].k, xs[1].tag, xs[2].peer.peer === xs[2], xs[2].peer.name, sum(xs[3]));
}

function viaPush(): any[] {
  const out: any[] = [];
  const p = new P(1);
  out.push(p, expando(2), pair(), chain(4), p);
  return out;
}
const a1 = viaPush();
show("push", a1);
console.log(a1[0] === a1[4], a1[0] === a1[1]);

function viaLiteral(): any[] {
  const p = new P(2);
  const e = expando(3);
  const pr = pair();
  const arr: any[] = [p, e, pr, chain(3)];
  return arr;
}
show("literal", viaLiteral());

function viaFrom(): any[] {
  const src: any[] = [new P(3), expando(4), pair(), chain(2)];
  return Array.from(src);
}
show("from", viaFrom());
function viaFromMap(): any[] {
  const ps = [new P(4), new P(5)];
  return Array.from(ps, (x) => x);
}
const fm = viaFromMap();
churn();
console.log("frommap", fm[0].hi("q"), fm[1].hi("q"), fm[0] === fm[1]);

function base(): any[] {
  return [new P(9), new P(5), expando(6), pair(), chain(5)];
}
show("slice", base().slice(1));
const cc = base().slice(0, 1).concat(base().slice(2));
show("concat", cc);
const mp = base()
  .map((x) => x)
  .slice(1);
show("map", mp);
const ft = base().filter((x, i) => i !== 0);
show("filter", ft);

// typed arrays: elements removed by length truncation, pop and shift
// stay alive in their new holder
const ps: P[] = [new P(10), new P(11), new P(12), new P(13)];
const kept: any = ps[3];
ps.length = 2;
churn();
console.log("trunc", kept.hi("k"), ps.length, (ps[1] as any).hi("r"));
const popped: any = ps.pop();
churn();
console.log("pop", popped.hi("o"), ps.length);
const shifted: any = ps.shift();
churn();
console.log("shift", shifted.hi("s"), ps.length, popped === shifted);

const ls = [
  { v: 1, next: null },
  { v: 2, next: null },
  { v: 3, next: null },
];
const lk: any = ls[2];
ls.length = 1;
const lp: any = ls.pop();
churn();
console.log("lits", lk.v, lp.v, ls.length);

const nodes: Node[] = [chain(3), chain(2)];
const nk: any = nodes.shift();
nodes.length = 0;
churn();
console.log("nodes", sum(nk), nk.next.next.v, nodes.length);
