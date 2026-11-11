// `.call` and `.apply` on a function value lay a literal argument out
// as the parameter after the thisArg, casting its `any` member
interface P { a: number }
interface W { t: P; k: number }
const v: any = { a: 3 };
const g = (w: W) => w.t.a + w.k;
console.log(g.call(null, { t: v, k: 1 }));
console.log(g.apply(null, [{ t: v, k: 2 }]));
const h = (x: number, w: W) => w.t.a + w.k + x;
console.log(h.call(null, 10, { t: v, k: 2 }));
console.log(h.apply(null, [20, { t: v, k: 2 }]));
