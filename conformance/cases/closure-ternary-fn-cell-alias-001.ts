// A choice between a local `const` aliasing a top-level function and a
// closure a call hands back: the alias holds the function's pointer,
// so the join picks that function's cell.
type F = (x: number) => number
function inc(x: number): number {
  return x + 10
}
function half(x: number): number {
  return x / 2
}
function mix(b: boolean): () => F {
  let m = 0.5
  if (b) return () => (x) => x + m
  return () => inc
}
function sel(c: boolean): number {
  const fp: F = inc
  const g: F = c ? fp : mix(true)()
  return g(1)
}
console.log(sel(true), sel(false))
function sel2(c: number): number {
  const a: F = half
  const b = inc
  const g: F = c > 1 ? a : c > 0 ? b : mix(c === 0)()
  return g(2.5)
}
console.log(sel2(2), sel2(1), sel2(0), sel2(-1))
function opt(f: F | null, x: number): number | null {
  return f === null ? null : f(x)
}
console.log(opt(null, 1), opt(inc, 0.75))
