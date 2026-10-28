// A choice between a `const` aliasing another `const` alias of a
// top-level function and a closure a call hands back: the chain of
// aliases holds the function's pointer, so the join picks that
// function's cell.
type F = (x: number) => number
function inc(x: number): number {
  return x + 10
}
function half(x: number): number {
  return x / 2
}
function tri(x: number): number {
  return x * 3
}
function mix(b: boolean): () => F {
  let m = 0.5
  if (b) return () => (x) => x + m
  return () => inc
}
function sel(c: boolean): number {
  const a = inc
  const b = a
  const g: F = c ? b : mix(true)()
  return g(1)
}
console.log(sel(true), sel(false))
function sel3(c: number): number {
  const a: F = half
  const b: F = a
  const d = b
  const g: F = c > 0 ? d : c < 0 ? mix(false)() : mix(true)()
  return g(3)
}
console.log(sel3(1), sel3(-1), sel3(0))
function both(c: boolean): number {
  const a = inc
  const b = c ? a : half
  const g: F = c ? b : mix(true)()
  return g(4) + b(0.5)
}
console.log(both(true), both(false))
// `tri` is read nowhere but through the chain, so only the chain
// can tell the forwarder pass it is a choice's function
function only(c: boolean): number {
  const p: F = tri
  const q: F = p
  const r: F = q
  const g: F = c ? r : mix(true)()
  return g(1.5)
}
console.log(only(true), only(false))
