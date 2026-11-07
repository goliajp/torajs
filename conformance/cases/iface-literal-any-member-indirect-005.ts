// an optional call and an object literal setter take a literal
// argument laid out as their parameter, casting its `any` member
interface P { a: number }
interface W { t: P; k: number }
const v: any = { a: 3 };
const g = (w: W) => w.t.a + w.k;
console.log(g?.({ t: v, k: 3 }));
const gn: ((w: W) => number) | undefined = Math.random() < 2 ? g : undefined;
console.log(gn?.({ t: v, k: 5 }));
const h = { f: (w: W) => w.t.a * w.k };
console.log(h.f?.({ t: v, k: 2 }));
const o = { r: 0, set w(x: W) { this.r = x.t.a + x.k } };
o.w = { t: v, k: 4 };
console.log(o.r);
