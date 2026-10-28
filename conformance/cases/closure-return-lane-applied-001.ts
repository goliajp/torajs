// A returned closure lands in a slot that carries its own annotation:
// a const, a parameter, a callback, an array element, an object field.
type F = (x: number) => number

function mk(): F {
  let k = 3
  return (x) => x + k
}
const h: F = mk()
console.log(h(1))
const g: () => F = mk
console.log(g()(1))
function use(f: F): number {
  return f(1)
}
console.log(use(mk()))
console.log([1, 2].map(mk()).join(","))

// the closure captures a variable it writes, and each call of the
// maker hands back a closure with its own copy of it
function counter(): F {
  let n = 0
  return (x) => {
    n += x
    return n
  }
}
const c1: F = counter()
const c2: F = counter()
console.log(c1(1), c1(2), c2(10), c1(3), c2(1))

// held in an array element and an object field, then read back
const fs: F[] = [counter(), mk()]
console.log(fs[0](5), fs[0](5), fs[1](5))
const box: { f: F } = { f: counter() }
console.log(box.f(7), box.f(7))
