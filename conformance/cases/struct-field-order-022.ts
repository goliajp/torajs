// The struct cell of an object of no class that a class type takes
// keeps its identity when its heap fields are arrays of heap elements
// (a string array, an array of class instances), read again through a
// receiver that may hold another layout.

class B { v = 1 }
class C { v = 1; tags: string[] = []; bs: B[] = [] }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }

type CO = { tags: string[]; v: number; bs: B[] };
const lit: CO = { tags: ["a"], v: 5, bs: [new B()] };
const a: any = lit;
const c: C = a;
c.v = 7;
console.log(lit.v, (c as any) === lit);
const p = new P();
p.c = c;
const n: N = p;
n.c.v = 8;
console.log(lit.v, n.c === n.c, (n.c as any) === lit, n.c.tags === lit.tags, n.c.bs === lit.bs);
n.c.tags.push("b");
n.c.bs[0].v = 9;
console.log(lit.tags.join(","), lit.bs[0].v);

// the object crossing by its type
const lit1: CO = { tags: ["c"], v: 1, bs: [] };
p.c = lit1;
console.log((n.c as any) === lit1, n.c === n.c, n.c.tags === lit1.tags);

// empty arrays
const lit2: CO = { tags: [], v: 1, bs: [] };
const a2: any = lit2;
const c2: C = a2;
p.c = c2;
console.log((n.c as any) === lit2, n.c.tags === lit2.tags, n.c.bs === lit2.bs);
