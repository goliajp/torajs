// A defaulted parameter declared `T | null` takes `undefined` from its
// caller, which binds the default (§10.2.11): a `T | undefined` value
// passed on, a method call, a method value, and an arrow alike. The
// body still sees `T | null`.
type Nd = { n: number };
function mk(): Nd { return { n: 2 }; }
function g(x: number | null = 1): number { return x === null ? -1 : x; }
function h(u: number | undefined): number { return g(u); }
console.log(h(undefined), h(5), g(null));
class C { t(x: number | null = 1): number { return x === null ? -1 : x; } }
function hc(c: C, u: number | undefined): number { return c.t(u); }
const c = new C();
const m = c.t;
console.log(hc(c, undefined), hc(c, 7), c.t(null), c.t(), m(undefined));
function k(x: Nd | null = null): number { if (x !== null) return x.n; return 0; }
function k2(x: Nd | null = mk()): number { if (x !== null) return x.n; return -1; }
const arrow = (x: Nd | null = null): number => (x !== null ? x.n : 9);
console.log(k(), k(undefined), k(mk()), k2(), k2(null), arrow(), arrow(undefined));
