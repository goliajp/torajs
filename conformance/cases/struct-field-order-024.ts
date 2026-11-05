// A getter of an object of no class laid out in another order than its
// class field's class, read through the run-time copy of a spread, runs
// once per read of its field and never on the way in; the object keeps
// its identity.

class C { v = 1; tags: string[] = []; f: () => number = () => 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }

let calls = 0;
const arr = ["g"];
type CO = { f: () => number; tags: string[]; v: number };
const lit: CO = { f: () => 2, tags: [], v: 5 };
Object.defineProperty(lit, "tags", { get() { calls++; return arr; } });
const p = new P();
p.c = lit;
const n: N = p;
type NO = { c: C; y: number };
const o: NO = n;
const d = { ...o, w: 1 };
console.log(calls);
const c = d.c;
console.log(calls, (c as any) === lit);
console.log(c.tags.length, c.tags === arr, calls);
console.log(d.c.tags[0], calls);
