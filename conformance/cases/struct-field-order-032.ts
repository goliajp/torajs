// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class the instances cross into
// through an object's field (`const hn: HN = hp`), so a read through
// the other class keeps the object's identity and a write through it
// lands.

class C { v = 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
type HP = { p: P };
type HN = { p: N };
const hp: HP = { p: new P() };
const hn: HN = hp;
const raw: any = { v: 7, extra: "e" };
hp.p.c = raw;
console.log(hn.p.c === hp.p.c, (hn.p.c as any) === raw);
hn.p.c.v = 9;
console.log(raw.v, hp.p.c.v);
const deep: { q: { p: P } } = { q: { p: new P() } };
const ndeep: { q: { p: N } } = deep;
deep.q.p.c = raw;
console.log(ndeep.q.p.c === raw, ndeep.q.p.c.v, ndeep.q.p.y);
