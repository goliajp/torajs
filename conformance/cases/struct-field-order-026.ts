// A class field the instance's own class declares `any`, read through a
// receiver of a class that declares it with a class type: the value
// crosses into the class type by its kind, never as the cell the `any`
// slot happens to hold.

class C { v = 1; tags: string[] = [] }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: any = new C() }

const p = new P();
p.c = { v: 5, tags: ["x"] };
const n: N = p;
console.log(n.c.v, n.c.tags.length, n.c.tags[0]);
const c = new C();
c.v = 6;
p.c = c;
console.log(n.c === c, n.c.v);
