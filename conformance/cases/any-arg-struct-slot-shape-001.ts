// A function value called through `any` with an object whose layout is
// not the parameter's own: the fields agree by name and coarse kind,
// but a nested object, an array field's elements or a function field's
// signature differ. Each read goes through the value handed in
// (§10.2.1.3 binds the argument as passed), so the program prints what
// the passed object holds; a value of the declared shape reads as typed.
type H = { f: (n: number) => number; k: number };
const fh = (h: H) => h.f(h.k) + 1;
const gh: any = fh;
const okH: H = { f: (n) => n * 2, k: 3 };
const otherH: { f: (s: string) => string; k: number } = { f: (s) => s + "!", k: 3 };
console.log(gh(okH), gh(otherH));

type S = { inner: { a: number } };
const fs = (s: S) => s.inner.a + 1;
const gs: any = fs;
const oS: { inner: { a: string } } = { inner: { a: "x" } };
const okS: S = { inner: { a: 4 } };
console.log(gs(oS), gs(okS));

type X = { xs: number[] };
const fx = (s: X) => s.xs[0] + 1;
const gx: any = fx;
const oX: { xs: string[] } = { xs: ["a"] };
const okX: X = { xs: [4] };
console.log(gx(oX), gx(okX));

type N = { inner: { a: number; b: number } };
const fn = (s: N) => s.inner.b + 1;
const gn: any = fn;
const oN: { inner: { a: number; c: string } } = { inner: { a: 1, c: "x" } };
const okN: N = { inner: { a: 1, b: 4 } };
console.log(gn(oN), gn(okN));
