// The struct cell of an object of no class that a class type with heap
// fields takes keeps its identity: a field read through a receiver that
// may hold another layout answers the object itself, a write through
// it is seen through the object, and a heap field reads the cell the
// object holds.

class C { v = 1; xs: number[] = []; f: () => number = () => 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }

type CO = { xs: number[]; v: number; q: string; f: () => number };
const lit: CO = { xs: [9], v: 5, q: "q", f: () => 2 };
const p = new P();
p.c = lit;
const n: N = p;
n.c.v = 7;
n.c.xs.push(1);
console.log(lit.v, n.c === p.c, (n.c as any) === lit, lit.xs.length, n.c.xs === lit.xs, n.c.f());
lit.v = 8;
lit.xs = [4, 5, 6];
console.log(n.c.v, n.c.xs.length, n.c.xs === lit.xs);

// through any, the same object
const a: any = lit;
const c2: C = a;
c2.v = 11;
console.log(lit.v, (c2 as any) === lit, c2.xs === lit.xs);

// an object of no class assigned to the class type directly
class B { v = 1 }
class H { y = 0; b: B = new B(); xs: number[] = []; f: () => number = () => 1 }
const nb = new B();
const ho: { b: B; y: number; xs: number[]; f: () => number } = { b: nb, y: 5, xs: [1], f: () => 2 };
const h: H = ho;
h.y = 9;
h.b.v = 4;
h.xs.push(7);
console.log(ho.y, (h as any) === ho, h.b === nb, ho.b.v, ho.xs.length, h.xs === ho.xs, h.f());

// a parsed object of no class keeps the copy its fields are cast in
const parsed: any = JSON.parse('{"y":2,"b":{"v":3},"xs":[4,5],"f":null}');
parsed.f = () => 3;
const q: H = parsed as H;
console.log(q.b.v, q.xs.length, q.y, q.f());
