// A local binding that shares a top-level function's name reaches its
// own value, never the function's: the local `mk` returns a closure
// handing back a declared function, the top-level one a capturing
// closure. Then a return typed as a union of function types.
type F = (x: number) => number
type G = (x: string) => string

function inc(x: number): number {
  return x + 1
}
function mk(): () => F {
  let k = 3
  return () => (x) => x + k
}
console.log(mk()()(2))

function run(): number {
  const mk = (): (() => F) => () => inc
  const h: () => F = mk()
  return h()(1)
}
console.log(run())

function runLet(): number {
  let mk = 10
  mk += 1
  return mk
}
console.log(runLet(), mk()()(1))

// the inner arrow takes no parameter type from a union return
function either(): () => F | G {
  return () => (x) => x
}
const ef = either()() as F
console.log(ef(2))
const eg = either()() as G
console.log(eg("s"))
