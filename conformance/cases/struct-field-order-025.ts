// The struct cell of an object of no class in a class field, read
// through the run-time copy of a spread, keeps its identity when its
// heap fields hold arrays of heap elements (a string array, an array
// of class instances) and an object of no class laid out in another
// order than its field's class; a field holding the object itself
// ends the judgment.

class B { v = 1 }
class I { a = 1; s = "i"; f: () => number = () => 1 }
class C { v = 1; tags: string[] = []; bs: B[] = []; i: I = new I(); f: () => number = () => 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }

const io: { s: string; a: number; f: () => number } = { s: "o", a: 2, f: () => 3 };
const i0: I = io;
type CO = { tags: string[]; v: number; bs: B[]; i: I; f: () => number };
const lit: CO = { tags: ["a"], v: 5, bs: [new B()], i: i0, f: () => 2 };
const p = new P();
p.c = lit;
const n: N = p;
type NO = { c: C; y: number };
const o: NO = n;
const d = { ...o, w: 1 };
d.c.v = 6;
d.c.tags.push("b");
d.c.bs[0].v = 7;
d.c.i.a = 8;
console.log(lit.v, lit.tags.join(","), lit.bs[0].v, io.a, d.w);
console.log((d.c as any) === lit, d.c === n.c, d.c.tags === lit.tags, (d.c.i as any) === io);

// a field holding the object itself
class S { k = 0; next: S | null = null; g: () => number = () => 0 }
class SH { s: S = new S(); y = 1 }
class SP { y = 2; s: S = new S() }
type SO = { next: S | null; k: number; g: () => number };
const so: SO = { next: null, k: 3, g: () => 1 };
const s0: S = so;
so.next = s0;
const sp = new SP();
sp.s = s0;
const sh: SH = sp;
type SHO = { s: S; y: number };
const sho: SHO = sh;
const e = { ...sho };
console.log((e.s as any) === so, e.s.next === e.s, e.s.k);
