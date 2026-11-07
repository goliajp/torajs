// an object literal passed through a closure field, a function field,
// a method, `.call` / `.apply` / `.bind` or a virtual method is laid
// out as the parameter's declared type
interface I { m(x?: number): number; n: number | undefined }
const f = (x?: number) => (x ?? 0) + 1;
const h = { g: (i: I) => i.n };
console.log(h.g({ m: f, n: 5 }), h.g({ m: f, n: undefined }));
function gi(i: I) { return i.n }
const hf = { g: gi };
console.log(hf.g({ m: f, n: 6 }));
interface H { g(i: I): number | undefined }
const hi: H = { g: (i: I) => i.n };
console.log(hi.g({ m: f, n: 7 }));
const gm = h.g;
console.log(gm({ m: f, n: 8 }));
const g = (i: I) => i.n;
console.log(g.call(undefined, { m: f, n: 9 }), gi.call(undefined, { m: f, n: 10 }));
console.log(g.apply(undefined, [{ m: f, n: 11 }]));
console.log(g.bind(undefined)({ m: f, n: 12 }));
const og: ((i: I) => number | undefined) | undefined = g;
const oh: { g?: (i: I) => number | undefined } = { g };
console.log(og?.({ m: f, n: 13 }), oh.g?.({ m: f, n: 14 }));
console.log(((i: I) => i.n)({ m: f, n: 15 }));
const ho = { t: 1, g(i: I) { return (i.n ?? 0) + this.t } };
console.log(ho.g({ m: f, n: 16 }));
class C { g(i: I): number | undefined { return i.n } }
class D extends C { g(i: I): number | undefined { return (i.n ?? 0) + 100 } }
const cs: C[] = [new C(), new D()];
for (const c of cs) console.log(c.g({ m: f, n: 17 }));
class K { g = (i: I) => i.n }
console.log(new K().g({ m: f, n: 18 }));
