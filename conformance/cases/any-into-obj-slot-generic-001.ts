// A value of any kind stored by name into an object-typed field inside a
// generic function or method, which is checked only once it is
// instantiated: through a type parameter receiver, a nested generic
// call, a closure, a receiver the body infers, a generic class's field
// and a literal key. The slot holds the value as it is (OrdinarySet).
// Each shape stores to a field of its own name.
type P = { x: number };
type A = { a: P };
type B = { b: P };
type C = { c: P };
type D = { d: P };
type E = { e: P };
type F = { f: P };
type G = { g: P };

const raw = (n: number): any => JSON.parse(`{"s":"q","x":${n}}`);

function setA<T extends A>(o: T, v: any) {
  o.a = v;
}
const a: A = { a: { x: 1 } };
setA(a, raw(5));
console.log("type parameter", a.a.x, typeof (a.a as any).s);

function setB<T extends B, V>(o: T, v: V) {
  o.b = v as any;
}
const b: B = { b: { x: 1 } };
setB(b, raw(6));
console.log("value parameter", b.b.x, typeof (b.b as any).s);

function innerC<T extends C>(o: T, v: any) {
  o.c = v;
}
function outerC<U extends C>(o: U, s: number) {
  innerC(o, raw(s));
}
const c: C = { c: { x: 1 } };
outerC(c, 7);
console.log("nested", c.c.x, typeof (c.c as any).s);

function eachD<T extends D>(os: T[], v: any) {
  os.forEach((o) => {
    o.d = v;
  });
}
const d: D = { d: { x: 1 } };
eachD([d], raw(8));
console.log("closure", d.d.x, typeof (d.d as any).s);

function makeE(): E {
  return { e: { x: 1 } };
}
const keep: E[] = [];
function fillE<T>(tag: T, v: any): T {
  const o = makeE();
  o.e = v;
  keep.push(o);
  return tag;
}
fillE(1, raw(9));
console.log("inferred", keep[0].e.x, typeof (keep[0].e as any).s);

class Box<T extends F> {
  h: T;
  constructor(h: T) {
    this.h = h;
  }
  put(v: any) {
    this.h.f = v;
  }
}
const f: F = { f: { x: 1 } };
new Box(f).put(raw(10));
console.log("class", f.f.x, typeof (f.f as any).s);

function setG<T extends G>(o: T, v: any) {
  o["g"] = v;
}
const g: G = { g: { x: 1 } };
setG(g, raw(11));
console.log("literal key", g.g.x, typeof (g.g as any).s);

type N = { n: P };
function never<T extends N>(o: T, v: any) {
  o.n = v;
}
const n: N = { n: { x: 1 } };
n.n = { x: 12 };
console.log("never called", n.n.x);

type Q = { q: P };
function typedQ<T extends Q>(o: T, v: P) {
  o.q = v;
}
const q: Q = { q: { x: 1 } };
typedQ(q, { x: 13 });
console.log("typed", q.q.x);
