// an `any` member of an object literal argument crosses into the
// parameter's typed field on every indirect call lane
interface P { a: number }
interface W { t: P; k: number }
const v: any = { a: 3 };
function gd(w: W) { return w.t.a + w.k }
console.log(gd({ t: v, k: 1 }));
const g = (w: W) => w.t.a + w.k;
console.log(g({ t: v, k: 2 }));
let gl = (w: W) => w.t.a * 10;
gl = (w: W) => w.t.a * 100;
console.log(gl({ t: v, k: 0 }));
const h = { g: (w: W) => w.t.a + w.k };
console.log(h.g({ t: v, k: 3 }));
const hd = { g: gd };
console.log(hd.g({ t: v, k: 4 }));
const fp: (w: W) => number = gd;
console.log(fp({ t: v, k: 5 }));
class C { g(w: W) { return w.t.a } }
class D extends C { g(w: W) { return w.t.a + 1 } }
const cs: C[] = [new C(), new D()];
for (const c of cs) console.log(c.g({ t: v, k: 1 }));
const c1 = new C();
console.log(c1.g({ t: v, k: 1 }));
function run(cb: (w: W) => number) { return cb({ t: v, k: 6 }) }
console.log(run((w) => w.t.a + w.k));
