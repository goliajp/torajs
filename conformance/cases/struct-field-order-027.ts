// A class field read by name through the struct cell of an object of
// no class whose own type declares the field wider than the class
// does (a `B` slot under a `D` field): a value its own writes put there
// reads as what it is.

class B { v = 1 }
class D extends B { w = 2; s = "abc" }
function gets(x: D): string { return x.s; }

// an object let in through `any` holding the field in another order
class C { v = 1; b: D = new D() }
class N { c: C = new C(); y = 2 }
class P { y = 3; c: C = new C() }
type CK = { b: D; v: number };
const ck: CK = { b: new D(), v: 0 };
const p = new P();
p.c = ck;
const n: N = p;
type NO = { c: C; y: number };
const o: NO = n;
const d = { ...o, w: 1 };
type CO = { b: B; v: number };
const lit: CO = { b: new D(), v: 5 };
const da: any = d;
da.c = lit;
const cc: C = d.c;
console.log(gets(cc.b), (cc as any) === lit);
lit.b = new B();
const x: D = cc.b;
console.log(typeof x.s, x.v);
console.log(gets(x));

// an object that crossed by its type, written through a wider alias
class C2 { v = 1; b: D = new D() }
class N2 { c: C2 = new C2(); y = 2 }
class P2 { y = 3; c: C2 = new C2() }
const ck2: CK = { b: new D(), v: 5 };
const p2 = new P2();
p2.c = ck2;
const n2: N2 = p2;
const c2: C2 = n2.c;
console.log(gets(c2.b), (c2 as any) === ck2);
const wide: { b: B; v: number } = ck2;
wide.b = new B();
console.log(c2.b.v, typeof c2.b.s);
console.log(gets(c2.b));
