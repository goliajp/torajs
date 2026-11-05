// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class the instances cross into
// through an array (`const ns: N[] = ps`), so a read through the other
// class keeps the object's identity and a write through it lands.

class C { v = 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
const ps: P[] = [new P()];
const ns: N[] = ps;
const raw: any = { v: 7, extra: "e" };
ps[0].c = raw;
console.log(ns[0].c.v, ns[0].c === ps[0].c, (ns[0].c as any) === raw);
ns[0].c.v = 9;
console.log(raw.v, ps[0].c.v);
const n0: N = ns[0];
console.log(n0.c === ns[0].c, n0.c.v);
const grid: P[][] = [[new P()]];
const ngrid: N[][] = grid;
grid[0][0].c = raw;
console.log(ngrid[0][0].c === raw, ngrid[0][0].c.v);
