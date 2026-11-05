// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class the instances cross into
// through a generic alias's field (`const bn: Box<N> = bp`) or a union
// annotation (`const u: N | string = p`), so a read through the other
// class keeps the object's identity and a write through it lands.

class C { v = 1 }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
type Box<T> = { b: T };
const raw: any = { v: 7, extra: "e" };

const bp: Box<P> = { b: new P() };
const bn: Box<N> = bp;
bp.b.c = raw;
console.log(bn.b.c === bp.b.c, (bn.b.c as any) === raw, bn.b.y);
bn.b.c.v = 9;
console.log(raw.v, bp.b.c.v);

const p = new P();
const u: N | string = p;
p.c = raw;
if (typeof u !== "string") {
  console.log(u.c === p.c, (u.c as any) === raw, u.y);
  u.c.v = 11;
}
console.log(raw.v, p.c.v);
