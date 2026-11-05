// A class field stored an `any` value through a receiver of one class
// widens the same-named field of a class whose instance was handed to
// a binding of the first (`const h: H = l`), so the write lands in that
// instance's own slot and a read through either class sees it.

class C { v = 1 }
class H { c: C = new C(); y = 2 }
class L { y = 3; c: C = new C() }
const l = new L();
const h: H = l;
const raw: any = { v: 7 };
h.c = raw;
console.log(l.c === h.c, (l.c as any) === raw, h.y, l.y);
l.c.v = 9;
console.log(raw.v, h.c.v);
