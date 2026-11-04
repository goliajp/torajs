type A = boolean
function f() {
  let x = "s"
  type A = typeof x
  type B = A
  let out = 0
  {
    type C = B[]
    const c: C = [x, x + "t"]
    out = c.length + c[1].length
  }
  const b: B = x + "!"
  return b + out
}
console.log(f())
const flag: A = true
console.log(flag)
function g() {
  type D = E
  let o = 2.5
  type E = typeof o
  const d: D = o * 2
  return d + 1
}
console.log(g())
function h() {
  const o = { n: 2, s: "w" }
  type E = typeof o
  type D = E
  const d: D = { n: 5, s: "z" }
  return d.n + d.s + o.s
}
console.log(h())
