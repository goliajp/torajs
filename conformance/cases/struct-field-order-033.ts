// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class the instances cross into
// through a map's values (`const mn: Map<string, N> = mp`), so a read
// through the other class keeps the object's identity and a write
// through it lands.

class C { v = 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
const p: P = new P();
const mp: Map<string, P> = new Map();
mp.set("a", p);
const mn: Map<string, N> = mp;
const raw: any = { v: 7, extra: "e" };
p.c = raw;
const n: N = mn.get("a")!;
console.log(n.c === p.c, (n.c as any) === raw, n.y);
n.c.v = 9;
console.log(raw.v, p.c.v);
mn.forEach((m: N) => console.log(m.c === raw, m.c.v, m.y));
mn.set("b", new N());
console.log(mp.get("b")!.y, mp.size);
