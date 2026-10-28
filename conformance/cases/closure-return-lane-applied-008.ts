// A parameter its body assigns an arrow to, or whose default is a
// closure cell, joins a choice beside a declared function and beside
// a call through a returned closure.
type F = (x: number) => number

function inc(x: number): number {
  return x + 10
}
function mix(b: boolean): () => F {
  let m = 3
  if (b) return () => (x) => x + m
  return () => inc
}
const pick = (b: boolean) => b

// a parameter its body assigns an arrow to, joined in a choice
function reassigned(p: F, c: boolean): number {
  if (c) p = (x) => x + 1
  const q: F = pick(c) ? p : inc
  const r: F = p || inc
  return q(1) + r(2)
}
console.log(reassigned(inc, true), reassigned(inc, false))
// a parameter whose default is a cell, joined in a choice
function defaulted(c: boolean, p: F = mix(c)()): number {
  const q: F = c ? p : inc
  const r: F = p ?? mix(!c)()
  return q(1) + r(2)
}
console.log(defaulted(true), defaulted(false), defaulted(true, inc), defaulted(false, (x) => x * 5))
