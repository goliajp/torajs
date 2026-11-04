// A local of a generator that holds the iterator of another
// generator's all-`any` twin (made with an `any` argument) and later
// an iterator of the original's class that no direct call there made:
// a binding, a conditional, a function's return. The local holds
// either, and the parameter is seen as passed in each.

function* h(n: number) {
  yield typeof n
}
const s: any = "5"
const o = h(1)
const flag = s.length > 0
function made() {
  return h(2)
}

function* fromBinding() {
  let it = h(s)
  yield it.next().value
  it = o
  yield it.next().value
}
for (const v of fromBinding()) console.log(v)

function* fromOthers() {
  let it = h(s)
  yield it.next().value
  it = flag ? h(3) : h(4)
  yield it.next().value
  it = made()
  yield it.next().value
}
for (const v of fromOthers()) console.log(v)

function* fromChoice() {
  let it = h(1)
  yield it.next().value
  it = flag ? h(s) : h(2)
  yield it.next().value
}
for (const v of fromChoice()) console.log(v)

function* g(n: number) {
  yield typeof n
  yield n + 1
}
function* direct() {
  let it = g(s)
  yield it.next().value
  it = g(1)
  yield it.next().value
  yield it.next().value
}
for (const v of direct()) console.log(v)

function* typedOnly() {
  let it = g(1)
  yield it.next().value
  it = g(2)
  yield it.next().value
  yield it.next().value
}
for (const v of typedOnly()) console.log(v)
