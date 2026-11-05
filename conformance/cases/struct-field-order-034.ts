// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class the instances cross into
// through a third type's field (`const hn: HN = hp`, each holding one
// of the two in `p`), so a read through the other class keeps the
// object's identity and a write through it lands.

class C { v = 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
interface HN { p: N }
class HP { p: P = new P() }
const raw: any = { v: 7, extra: "e" };

const hp = new HP();
const hn: HN = hp;
hp.p.c = raw;
console.log(hn.p.c === hp.p.c, (hn.p.c as any) === raw, hn.p.y);
hn.p.c.v = 9;
console.log(raw.v, hp.p.c.v);
