// A nested conditional or a logical `||` choosing between a generator's
// iterator and the iterator of its all-`any` twin (a call handed an
// `any` argument), stored into another generator's local and returned
// from a function whose return type is inferred. The slot holds
// either, and the parameter is seen as passed.

function* h(n: number) {
  yield typeof n
  yield n
}
const s: any = "5"
const flag = s.length > 0
const flag2 = s.length > 3

function* nested() {
  let it = h(1)
  it = flag ? (flag2 ? h(3) : h(s)) : h(2)
  yield it.next().value
  yield it.next().value
}
for (const v of nested()) console.log("local nested", v)

function* orElse() {
  let it = h(1)
  const z = flag2 ? null : h(4)
  it = z || h(s)
  yield it.next().value
  yield it.next().value
}
for (const v of orElse()) console.log("local or", v)

function mk() {
  if (flag2) return h(1)
  return flag ? (flag2 ? h(3) : h(s)) : h(2)
}
const a = mk()
console.log("return nested", a.next().value, a.next().value)

function mkOr(x: number) {
  const y = x > 0 ? null : h(1)
  return y || h(s)
}
const c = mkOr(1)
console.log("return or", c.next().value, c.next().value)
