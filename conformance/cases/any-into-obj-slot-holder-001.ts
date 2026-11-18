// A value of any kind stored by name into a field declared with an
// object or a function type, through a receiver whose type the program
// never writes on a binding: a function's return, an array element, a
// member of an untyped literal, a cast. The slot holds the value as it
// is (OrdinarySet), and every read through the field sees that value.
// Each holder stores to a field of its own name.
type P = { x: number };
type R = { a: P; n: number };
type E = { b: P; n: number };
type C = { c: P; n: number };
type K = { d: P; n: number };
type D = { e: P; n: number };
type G = { g: () => number; n: number };
type M = { m: P; n: number; read(): number };

const raw = (): any => JSON.parse('{"s":"q","x":5}');

function makeR(): R {
  return { a: { x: 1 }, n: 2 };
}
const r = makeR();
r.a = raw();
console.log("return", r.a.x, typeof (r.a as any).s, r.n);

const es: E[] = [{ b: { x: 1 }, n: 3 }];
es[0].b = raw();
console.log("element", es[0].b.x, typeof (es[0].b as any).s, es[0].n);

function makeNest() {
  return { h: { c: { x: 1 }, n: 4 } };
}
const o = makeNest();
o.h.c = raw();
console.log("nested", o.h.c.x, typeof (o.h.c as any).s, o.h.n);

const k = JSON.parse('{"d":{"x":1},"n":5}') as K;
k["d"] = raw();
console.log("literal key", k.d.x, typeof (k.d as any).s, k.n);

function makeD(): D {
  return { e: { x: 1 }, n: 6 };
}
const d = makeD();
({ e: d.e } = { e: raw() });
console.log("destructuring", d.e.x, typeof (d.e as any).s, d.n);

function makeG(): G {
  return { g: () => 1, n: 7 };
}
const g = makeG();
const nine: any = () => 9;
g.g = nine;
console.log("function", g.g());
g.g = JSON.parse("7");
console.log("function", typeof g.g, g.n);

function makeM(): M {
  return {
    m: { x: 1 },
    n: 8,
    read() {
      return this.m.x;
    },
  };
}
const m = makeM();
m.m = raw();
console.log("method", m.read(), typeof (m.m as any).s);

const absent = makeR();
absent.a = JSON.parse('{"x":1}');
console.log("absent", typeof (absent.a as any).s, (absent.a as any).s === undefined);

type T = { t: P; n: number };
const typed: T = { t: { x: 1 }, n: 9 };
typed.t = { x: 3 };
console.log("typed", typed.t.x, typed.n);
