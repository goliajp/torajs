// A function value whose return is itself a function, filled by a
// closure literal that returns a closure: the inner call takes the
// closure the inner literal hands back, at every depth.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}

// declared return, a closure literal returning a closure binding
function mk(): () => F {
  return () => f
}
console.log(mk()()(1))

// the returned closure captures the outer parameter
function mkK(k: number): () => (x: number) => number {
  return () => (x: number) => x + k
}
const g = mkK(10)
const h = g()
console.log(h(1), g()(2), mkK(3)()(4))

// a const binding annotated with the type, one and two levels down
const mk1: () => F = () => f
console.log(mk1()(1))
const mk2: () => () => F = () => () => f
console.log(mk2()()(5))

// one literal returns a closure, the other a declared function
function mix(b: boolean): () => F {
  if (b) return () => f
  return () => inc
}
console.log(mix(true)()(1), mix(false)()(1))

// handed to a parameter of the type
function app(p: () => F): number {
  return p()(1)
}
console.log(app(() => f))

// held in a const before it is returned
function viaLocal(): () => F {
  const c = () => f
  return c
}
console.log(viaLocal()()(1))

// curried arrows, and a returned closure handed to map
const add = (k: number) => (x: number) => x + k
console.log([1, 2].map(add(3)).join(","))
function curry(a: number): (b: number) => (c: number) => number {
  return (b: number) => (c: number) => a * 100 + b * 10 + c
}
console.log(curry(1)(2)(3))
const c1 = curry(4)
const c2 = c1(5)
console.log(c2(6), [7, 8].map(c1(9)).join(","))

// a declared function returned unchanged keeps its own lane
function mkInc(): () => F {
  return () => inc
}
console.log(mkInc()()(4))
