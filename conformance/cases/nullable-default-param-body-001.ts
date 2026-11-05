// The body of a function with a defaulted nullable parameter binds the
// members its annotation admits, a generic alias included. An omitted or
// `undefined` argument binds the default. A write may still store what
// the annotation admits.
type N<T> = T | null;
function g(x: N<number> = 1): number { if (x !== null) return x + 1; return 0; }
console.log(g(), g(5), g(null), g(undefined));
type M = string | null;
const h = (s: M = "d"): string => (s !== null ? s.toUpperCase() : "-");
console.log(h(), h("x"), h(null), h(undefined));
type Nd = { n: number };
function u(): Nd | undefined { return undefined; }
function a(x: Nd | null | undefined = { n: 1 }): number { if (x != null) return x.n; return 0; }
function e(x: Nd | undefined = { n: 2 }): number { return x !== undefined ? x.n : -1; }
function b(x: Nd | null | undefined = { n: 1 }): string {
  const was = x == null ? "null" : "n" + x.n;
  x = u();
  return was + (x === undefined ? " u" : " d");
}
console.log(a(), a(undefined), a(null), a({ n: 5 }), e(), e(undefined), b(), b(null));
