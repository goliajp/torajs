// A parameter whose type comes from its call sites (an array of a
// generator's iterators) stored a conditional choosing between that
// generator's iterator and its all-`any` twin's (a call handed an
// `any` argument), then read back through the element.

function* h(n: number) {
  yield n
  yield typeof n
}
const s: any = "5"
const flag = s.length > 0

function f(a, c) {
  a[0] = c ? h(1) : h(s)
  const it = a[0]
  return [it.next().value, it.next().value]
}
console.log("cond twin", f([h(2)], !flag))
console.log("cond orig", f([h(2)], flag))

function g(a) {
  a[1] = flag ? h(s) : h(9)
  return a[1].next().value + "|" + a[0].next().value
}
console.log("second slot", g([h(7), h(8)]))

function d(a) {
  a[0] = h(s)
  return a[0].next().value
}
const held = [h(4)]
console.log("direct", d(held), held[0].next().value)
const held2 = [h(5)]
console.log("held cond", f(held2, false), JSON.stringify(held2[0].next()))
