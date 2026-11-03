// A binding that holds a generator's iterator made with an `any`
// argument (the generator's all-`any` twin) and, at another time, one
// made with a typed argument holds either: the parameter is seen as
// passed in both.

function* g(n: number) {
  yield typeof n
  yield n
}
const s: any = "5"
const five: any = 5

let it = g(five)
console.log(it.next().value)
it = g(1)
console.log(it.next().value, it.next().value)

function f() {
  let it2 = g(1)
  console.log(it2.next().value)
  it2 = g(s)
  console.log(it2.next().value, it2.next().value)
}
f()

const flag = s.length > 0
const pick = flag ? g(s) : g(1)
console.log(pick.next().value, pick.next().value)

function mk() {
  return g(s)
}
function mk2(b: boolean) {
  if (b) return g(1)
  return g(s)
}
function mk3(b: boolean) {
  return b ? g(2) : g(s)
}
const mkArrow = () => g(s)
for (const p of [mk(), mk2(false), mk2(true), mk3(false), mk3(true), mkArrow()]) {
  console.log(p.next().value, p.next().value)
}

for (const p of [g(s), g(3)]) console.log(p.next().value)
