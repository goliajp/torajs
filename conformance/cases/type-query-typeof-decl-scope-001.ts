// a query's answer means what it means where the binding is declared,
// not where the query that reads it sits
const a: string = "hello"
const b: typeof a = a
function f() {
  const a: number = 1.5
  const c: typeof b = JSON.parse('"x"')
  return c + a
}
console.log(f(), f().length)

type T = string
const s: T = "s"
function g() {
  const n: number = 2.5
  type T = typeof n
  const t: T = n
  const d: typeof s = JSON.parse('"y"')
  return d + t
}
console.log(g(), g().length)
