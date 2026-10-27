// `return c` reads the parameter, not the block's own `const c`
// holding a closure literal: the returned value is whatever the
// caller handed in, so the return keeps the lane the argument has.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}
let t = false
function mk(c: () => F): () => F {
  if (t) {
    const c = () => f
    console.log(c()(0))
  }
  return c
}
console.log(mk(() => inc)()(1))
t = true
console.log(mk(() => inc)()(2))
