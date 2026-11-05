// A class method whose return type is inferred returning the iterator
// of a generator's all-`any` twin (a call handed an `any` argument),
// and a `let` widened by holding both the original's and the twin's
// iterator, driven by `for...of`, spread and `return()`.

function* h(n: number) {
  yield typeof n
  yield n
  yield 7
}
const s: any = "5"

class K {
  make() {
    return h(s)
  }
}
const k = new K()
const m = k.make()
console.log("method", m.next().value, m.next().value)
console.log("method spread", [...k.make()])

let it = h(1)
it = h(s)
for (const v of it) console.log("for-of", v)

let it2 = h(2)
it2 = h(s)
console.log("spread", [...it2])

let it3 = h(3)
it3 = h(s)
console.log("next", it3.next().value)
console.log("return", JSON.stringify(it3.return(9)))
console.log("after", JSON.stringify(it3.next()))

const f = () => h(s)
const fa = f()
console.log("arrow", fa.next().value, fa.next().value)
const its = [1, 2].map((x) => (x > 1 ? h(s) : h(x)))
for (const i of its) console.log("map", i.next().value, i.next().value)
