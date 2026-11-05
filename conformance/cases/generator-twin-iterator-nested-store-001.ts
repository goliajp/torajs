// An element of a nested array and of an object literal's array field
// the compiler typed by a generator's iterator, stored a conditional
// choosing between that iterator and its all-`any` twin's (a call
// handed an `any` argument), and an arrow's and a method's parameter
// stored the same; each reads back the value as passed.

function* h(n: number) {
  yield typeof n
  yield n
}
const s: any = "5"
const flag = s.length > 0
const arrs = [[h(1)]]
arrs[0][0] = flag ? h(s) : h(2)
console.log("nested index", arrs[0][0].next().value)
const box = { a: [h(1)] }
box.a[0] = flag ? h(s) : h(2)
console.log("field index", box.a[0].next().value)
const k = (a) => {
  a[0] = flag ? h(s) : h(2)
  return a[0].next().value
}
console.log("arrow param", k([h(3)]))
class C {
  m(a) {
    a[0] = flag ? h(s) : h(2)
    return a[0].next().value
  }
}
console.log("method param", new C().m([h(4)]))
