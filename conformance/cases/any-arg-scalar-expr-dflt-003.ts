// A nested function whose default reads the enclosing function's
// locals, handed an `any` argument: an `undefined` takes the default
// (§10.2.11), evaluated where the declaration's list sees those locals;
// any other value binds as passed (§10.2.1.3).

function outer(k: number) {
  function f(x: number = k + 1) {
    return x
  }
  function g(x: number = Math.floor(2.5)) {
    return x
  }
  function s(x: string = String(k) + "z") {
    return x
  }
  function two(a: number, b: number = k * 2) {
    return a + b
  }
  const u: any = undefined
  const v: any = "7"
  const n: any = null
  console.log(f(u), f(v), f(), f(3), f(n))
  console.log(g(u), g(v), typeof g(v), g(u as number))
  console.log(s(u), s(v), s(), typeof s(n))
  console.log(two(1, u), two(1, v), two(1))
  return f(u)
}
console.log(outer(5))
