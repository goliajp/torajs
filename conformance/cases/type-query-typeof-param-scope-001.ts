let x = "s"
function f(a: typeof x) {
  const x = 1
  return a
}
console.log(f("q"), f("q").length)
function g(a: typeof x, n: number): typeof x {
  const x = n * 2
  const y: typeof x = x + 1
  return a.length + y
}
console.log(g("r", 3))
const h = (a: typeof x): typeof x => {
  const x = [1, 2]
  x.push(a.length)
  return x
}
console.log(h("tu"))
function k(a: typeof x): typeof x {
  var x = 5
  return a + x
}
console.log(k("v"))
type T = string
function m(a: T): T {
  type T = number
  const n: T = 2
  return a + n
}
console.log(m("w"))
