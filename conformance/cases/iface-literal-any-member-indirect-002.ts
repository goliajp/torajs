// the parameter's own field type decides what an `any` member may be,
// a nullable field taking `undefined`, through a function value
interface P { a: number }
interface W { t: P; k: number }
interface W2 { t: P | undefined; k: number }
const v: any = { a: 3 };
const u: any = undefined;
function gd(w: W) { return w.t.a }
console.log(gd({ t: v, k: 1 }));
const g = (w: W2) => (w.t === undefined ? -1 : w.t.a);
console.log(g({ t: u, k: 1 }));
console.log(g({ t: v, k: 1 }));
const h = { g: (w: W2) => (w.t === undefined ? -2 : w.t.a + 1) };
console.log(h.g({ t: u, k: 1 }));
console.log(h.g({ t: v, k: 1 }));
interface O { t?: P }
const go = (o: O) => (o.t === undefined ? "none" : o.t.a);
console.log(go({ t: u }));
console.log(go({ t: v }));
