// An object literal's field, an array's element and a class field the
// compiler typed by a generator's iterator, later stored the iterator
// of its all-`any` twin (a call handed an `any` argument) or a
// conditional choosing between the two. Each holds either, and the
// parameter is seen as passed.

function* h(n: number) {
  yield n
  yield n * 2
}
const s: any = "5"
const flag = s.length > 0

function show(label: string, v: any) {
  console.log(label, typeof v, v)
}

const o = { it: h(1) }
o.it = h(s)
show("field direct", o.it.next().value)
const o2 = { it: h(1) }
o2.it = flag ? h(s) : h(2)
show("field cond", o2.it.next().value)

const a = [h(1)]
a[0] = h(s)
show("index direct", a[0].next().value)
const a2 = [h(1)]
a2[0] = flag ? h(s) : h(2)
show("index cond", a2[0].next().value)

const p = [h(1)]
p.push(h(s), h(3))
for (const it of p) show("push", it.next().value)
const p2 = [h(1)]
p2.push(flag ? h(s) : h(2))
show("push cond", p2[1].next().value)

class Box {
  it = h(1)
}
const b = new Box()
b.it = flag ? h(s) : h(2)
show("class field", b.it.next().value)
b.it = h(s)
show("class field direct", b.it.next().value)

var gv = h(1)
function reset() {
  gv = flag ? h(s) : h(2)
}
reset()
show("global", gv.next().value)
