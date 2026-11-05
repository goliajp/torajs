// The struct cell of an object of no class that a class type takes
// keeps its identity when a field of it holds an object of no class
// laid out in another order than that field's class, read through a
// receiver that may hold another layout and through the run-time copy
// of a spread; an object holding itself ends the judgment.

class I { a = 1; s = "i" }
class C { v = 1; i: I = new I() }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }

type IO = { s: string; a: number };
type CO = { i: IO; v: number };
const inner: IO = { s: "x", a: 4 };
const io: I = inner;
const lit: CO = { i: inner, v: 5 };
const a: any = lit;
const c: C = a;
const p = new P();
p.c = c;
const n: N = p;
n.c.i.a = 8;
console.log(inner.a, io.a, (n.c as any) === lit, (n.c.i as any) === inner, n.c === n.c);

// the run-time copy of a spread holds the same object
type NO = { c: C; y: number };
const o: NO = n;
const d = { ...o, w: 1 };
d.c.v = 6;
console.log(lit.v, (d.c as any) === lit, d.c === n.c, d.w);

// an object holding itself
type SO = { next: SO | null; k: number };
class S { k = 0; next: S | null = null }
class SH { s: S = new S(); y = 1 }
class SP { y = 2; s: S = new S() }
const cyc: SO = { next: null, k: 3 };
cyc.next = cyc;
const sa: any = cyc;
const s: S = sa;
const sp = new SP();
sp.s = s;
const sh: SH = sp;
console.log((sh.s as any) === cyc, sh.s.next === sh.s, sh.s.k);
