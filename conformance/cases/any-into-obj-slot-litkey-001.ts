// A value of any kind stored through a literal key that is not an
// identifier (`h["a-b"] = v`, `h[0] = v`) into a field declared with an
// object or a function type: the slot holds the value as it is
// (OrdinarySet), whether the receiver is an annotated binding, a class
// instance or a parameter, and a read through the field sees that value.
type P = { x: number };
type H = { "a-b": P; n: number };
type N = { 0: P; n: number };
type F = { "a-b": () => number; n: number };
class Q {
  x: number = 1;
}
class K {
  "a-b": Q = new Q();
  n: number = 2;
}

const raw: any = JSON.parse('{"s":"q","x":5}');

const h: H = { "a-b": { x: 1 }, n: 2 };
h["a-b"] = raw;
console.log("ann", h["a-b"].x, typeof (h["a-b"] as any).s, h.n);

const k = new K();
k["a-b"] = raw;
console.log("class", k["a-b"].x, typeof (k["a-b"] as any).s, k.n);

const m: N = { 0: { x: 1 }, n: 2 };
m[0] = raw;
console.log("num", m[0].x, typeof (m[0] as any).s, m.n);

function st(o: H, v: any) {
  o["a-b"] = v;
}
const g: H = { "a-b": { x: 1 }, n: 3 };
st(g, JSON.parse('{"x":7,"s":"r"}'));
console.log("param", g["a-b"].x, typeof (g["a-b"] as any).s, g.n);

const f: F = { "a-b": () => 1, n: 4 };
const fn: any = () => 9;
f["a-b"] = fn;
console.log("fn", f["a-b"]());
f["a-b"] = JSON.parse("7");
console.log("fn", typeof f["a-b"], f.n);

const t: H = { "a-b": { x: 1 }, n: 5 };
t["a-b"] = { x: 3 };
console.log("typed", t["a-b"].x, t.n);
