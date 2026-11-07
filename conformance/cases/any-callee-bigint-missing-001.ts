// A function, method or arrow with `bigint` parameters called through
// an `any` value binds a missing argument as `undefined` and any other
// argument as passed (§10.2.1.3); nothing converts it to a bigint.

function show(x: bigint) {
  return typeof x + " " + String(x)
}
const g: any = show
console.log(g())
console.log(g(5n))
console.log(g("7"))
console.log(g(null), g(3))

class D {
  m(x: bigint, y?: bigint) {
    return [typeof x, typeof y].join(",")
  }
}
const d: any = new D()
console.log(d.m(), d.m(1n), d.m(1n, 2n), d.m("a", 2))

const h = (a: bigint, b: bigint) => (a === undefined ? "u" : String(a + (b ?? 0n)))
const hh: any = h
console.log(hh(), hh(3n), hh(3n, 4n))

function two(x: bigint, y: bigint) {
  return x * 2n + (y ?? 1n)
}
const t: any = two
console.log(String(t(3n, 4n)), String(t(3n)))

function sym(x: symbol) {
  return typeof x
}
const gs: any = sym
console.log(gs(), gs(Symbol("q")), gs("7"))
