// An object let in through `any` whose array field holds instances of
// a wider class than the class field's element (`B[]` under `D[]`),
// and whose closure field has another signature than the class's: an
// element written later through the object's own type, and the
// closure, read as what they are.

class B { v = 1 }
class D extends B { w = 2; s = "abc" }
class H { y = 0; bs: D[] = [] }
type HO = { bs: B[]; y: number };
const lit: HO = { bs: [new D()], y: 5 };
const a: any = lit;
const h: H = a;
lit.bs.push(new B());
console.log(h.bs.length, h.bs[0].w, h.bs[1].w, typeof h.bs[1].s);
lit.bs[0] = new B();
console.log(h.bs[0].w);
for (const d of h.bs) console.log(d.v, d.w);

class F { y = 0; f: (x: number) => number = (x) => x + 1 }
type FO = { f: (x: number) => number; y: number };
const fl: FO = { f: (x) => x * 2, y: 5 };
const fa: any = fl;
const hf: F = fa;
console.log(hf.f(3));
type FW = { f: any; y: number };
const lw: FW = { f: (s: string) => s + "!", y: 1 };
const aw: any = lw;
const hw: F = aw;
console.log(hw.f(3));
lw.f = (s: string) => s.length;
console.log(hw.f(3));
type FS = { f: (s: string) => string; y: number };
const ls: FS = { f: (s: string) => s + "?", y: 1 };
const as2: any = ls;
const hs: F = as2;
console.log(hs.f(3));
