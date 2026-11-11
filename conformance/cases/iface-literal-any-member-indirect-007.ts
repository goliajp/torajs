// the boxed lanes (an optional call through a capturing closure, a
// rest-tail callee, a spread call, a slot holding another face) pass an
// object literal argument the callee's boxed entry casts
interface P { a: number }
interface W { t: P; k: number }
const v: any = { a: 3 };
let b = 0;
const g = (w: W) => w.t.a + w.k + b;
const gn: ((w: W) => number) | undefined = Math.random() < 2 ? g : undefined;
console.log(gn?.({ t: v, k: 5 }));
const o = { f: (w: W, ...r: number[]) => w.t.a + w.k + r.length };
console.log(o.f({ t: v, k: 1 }));
const f = (w: W, ...r: number[]) => w.t.a + w.k + r.length;
console.log(f({ t: v, k: 2 }, 7));
const box: ((w: W, ...r: number[]) => number)[] = [f];
console.log(box[0]({ t: v, k: 3 }));
const p = (w: W) => w.t.a + w.k;
console.log(p(...[{ t: v, k: 6 }]));
console.log(p.apply(null, [{ t: v, k: 7 }, ...[]]));
const xs: number[] = [10];
const q = (x: number, w: W) => w.t.a + w.k + x;
console.log(q(...xs, { t: v, k: 8 }), q.call(null, ...xs, { t: v, k: 9 }));
interface H { f: (w: W) => number }
const h: H = { f: function (this: any, w: W) { return w.t.a + w.k } };
console.log(h.f({ t: v, k: 11 }));
const hs: ((w: W) => number)[] = [(w: W) => w.t.a + w.k + 1, function (w: W) { return w.t.a }];
console.log(hs[0]({ t: v, k: 13 }), hs[1]({ t: v, k: 0 }));
