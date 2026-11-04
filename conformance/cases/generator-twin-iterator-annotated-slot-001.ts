// A return type and a generator's local the program annotated with a
// class of its own, handed a conditional choosing between a generator's
// iterator and its all-`any` twin's (a call handed an `any` argument).
// The written type stays: the iterator is read back through `any`.

function* h(n: number) {
  yield typeof n
  yield n
}
const s: any = "5"
const flag = s.length > 0

class E {}

function mk(c: boolean): E {
  return c ? h(1) : h(s)
}
const r1: any = mk(true)
const r2: any = mk(false)
console.log("fn", r1.next().value, r1.next().value, r2.next().value, r2.next().value)
console.log("fn instanceof", mk(flag) instanceof E)

class K {
  make(c: boolean): E {
    return c ? h(3) : h(s)
  }
}
const m: any = new K().make(!flag)
console.log("method", m.next().value, m.next().value)

function* outer(c: boolean) {
  let x: E = c ? h(4) : h(s)
  const y: any = x
  yield y.next().value
  yield y.next().value
  yield x instanceof E
}
console.log("local", [...outer(true)], [...outer(false)])
