// A parameter a choice joins with a closure cell takes the closure
// lane; its callers may hand it a choice between their own fn-typed
// parameter and a declared function.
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

function either(p: F | null, c: boolean): number {
  const q: F = p ?? mix(c)()
  const r: F = c ? mix(c)() : (p ?? inc)
  return q(1) + r(2)
}
function outer(h: F): number {
  return either(pick(true) ? h : inc, true) + either(pick(false) ? h : inc, false)
}
function outer2(h: F, c: boolean): number {
  return either(c ? inc : h, c) + either(h || inc, c)
}
const dbl = (x: number) => x * 2
function wrap(x: number): number {
  return x * 3
}
console.log(outer(inc), outer(wrap), outer(dbl))
console.log(outer2(inc, true), outer2(wrap, false), outer2(dbl, true))

// a parameter `&&` joins with a cell
function both(p: F | null, c: boolean): number {
  const s: F = (p && mix(c)()) || inc
  return s(5)
}
console.log(both(null, true), both(inc, true), both(inc, false), both(dbl, true))
function both2(p: F | null, c: boolean): number {
  const t = p && mix(c)()
  return t ? t(5) : 0
}
console.log(both2(null, true), both2(inc, true), both2(inc, false), both2(dbl, false))

// a call's result, a binding, an element and a field
function getF(): F {
  return inc
}
function outer3(h: F, c: boolean): number {
  const k: F = h
  return either(getF(), c) + either(c ? k : getF(), c) + either(pick(c) ? getF() : h, !c)
}
const hs: F[] = [inc]
const o = { f: inc }
console.log(outer3(inc, true), outer3(inc, false), either(hs[0], true), either(o.f, false))
