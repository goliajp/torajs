// bindings from `yield` and from a `for-of` head shadow an outer name
// for a query
const v: number = 1.5
function* g() {
  const v = yield 1
  const w: typeof v = v
  console.log(w)
}
const it = g()
it.next()
it.next("hello")

function h(s: string) {
  for (const v of s.split(",")) {
    const w: typeof v = v
    console.log(w + "!", w.length)
  }
}
h("a,b")

function k(xs: string[]) {
  let last = ""
  for (var v of xs) {
    last = v
  }
  const z: typeof v = last
  return z
}
console.log(k(["p", "q"]))
