// Class instances and object literals (mutually referencing pairs, a
// literal linked list, a literal with an expando property) leave their
// holder through Promise.resolve(x).then and generator yield; the
// holder dies, and fields, methods and identity read back through
// `any` stay correct.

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

function* gen(i: number) {
  const p = new P(i);
  yield p;
  yield expando(i + 1);
  yield pair();
  yield chain(i);
  yield p;
}
function collect(): any[] {
  const out: any[] = [];
  for (const v of gen(3)) out.push(v);
  return out;
}
const g = collect();
churn();
console.log("gen", g[0].hi("g"), g[1].k, g[1].tag, g[2].peer.peer === g[2], g[2].peer.name, sum(g[3]), g[0] === g[4]);
const it = gen(5);
const y0: any = it.next().value;
it.return(undefined);
churn();
console.log("gen-return", y0.hi("r"));
const spreadGen = [...gen(6)] as any[];
churn();
console.log("gen-spread", spreadGen[0].hi("s"), spreadGen[1].tag, sum(spreadGen[3]));

function viaPromise(i: number): Promise<any> {
  const p = new P(i);
  return Promise.resolve(p).then((v) => {
    const w: any = v;
    churn();
    console.log("then", w.hi("t"));
    return { inner: v, e: expando(i), c: pair(), d: chain(3) };
  });
}
viaPromise(7).then((r: any) => {
  churn();
  console.log("then2", r.inner.hi("u"), r.e.tag, r.c.peer.name, sum(r.d));
});
function viaPromiseLit(): Promise<any> {
  const lit = expando(8);
  const pr = pair();
  return Promise.resolve(lit).then((v: any) => {
    churn();
    return [v, pr, v];
  });
}
viaPromiseLit().then((xs: any[]) => {
  churn();
  console.log("then-lit", xs[0].k, xs[0].tag, xs[1].peer.peer === xs[1], xs[0] === xs[2]);
});
function viaPromiseChain(): Promise<any> {
  return Promise.resolve(chain(4));
}
viaPromiseChain()
  .then((n: any) => n)
  .then((n: any) => {
    churn();
    console.log("then-chain", sum(n), n.next.v);
  });
async function viaAwait(): Promise<string> {
  const v: any = await Promise.resolve(new P(9));
  churn();
  return v.hi("a");
}
viaAwait().then((s) => console.log("await", s));
console.log("sync-end");
