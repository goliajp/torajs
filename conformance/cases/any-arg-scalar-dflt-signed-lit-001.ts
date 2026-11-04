// A default spelled `-1`, `-0`, `Infinity` or `NaN` is a literal like
// `1`: an `any` argument that is `undefined` at run time takes it, and
// `null` or a value of another kind is bound as passed (§10.2.1.3).

function neg(x: number = -1): string {
  return typeof x + ":" + x
}
function inf(x: number = Infinity): string {
  return typeof x + ":" + x
}
function ninf(x: number = -Infinity): string {
  return typeof x + ":" + x
}
function nz(x: number = -0): string {
  return typeof x + ":" + 1 / x
}
function nan(x: number = NaN): string {
  return typeof x + ":" + x
}
function frac(x: number = -2.5): string {
  return typeof x + ":" + x
}
const u: any = [undefined][0]
const n: any = [null][0]
const s: any = "5"
console.log(neg(u), neg(n), neg(s), neg(), neg(3))
console.log(inf(u), inf(n), inf(), ninf(u), ninf(n), ninf())
console.log(nz(u), nz(n), nz(), nz(0))
console.log(nan(u), nan(n), nan(), frac(u), frac(s), frac())

// the same defaults through a call of the function as a value
const fs: any[] = [neg, inf, nz, nan, frac]
console.log(fs.map((f) => f(u)).join(" "), fs.map((f) => f()).join(" "))
