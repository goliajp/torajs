// A function returning `() => F` whose closure returns an arrow with
// unannotated parameters: the arrow takes its parameter types from the
// declared return, and what the second call hands back lands in a
// const, a parameter, a callback and another const of the outer type.
type F = (x: number) => number

function mk(): () => F {
  let k = 3
  return () => (x) => x + k
}
console.log(mk()()(1))
const h: F = mk()()
console.log(h(1))
const g: () => F = mk()
console.log(g()(2))
function use(f: F): number {
  return f(1)
}
console.log(use(mk()()))
console.log([1, 2].map(mk()()).join(","))

// the captured parameter, and one closure per call
function adder(k: number): () => F {
  return () => (x) => x + k
}
const a1 = adder(10)
const a2 = adder(20)
console.log(a1()(1), a2()(1), a1()(2))

// a mutable capture shared by the closures one call hands back
function tally(): () => F {
  let n = 0
  return () => (x) => {
    n += x
    return n
  }
}
const t = tally()
const t1: F = t()
const t2: F = t()
console.log(t1(1), t2(2), t1(3), tally()()(100))

// a method of the same shape
class K {
  mk(): () => F {
    return () => (x) => x * 2
  }
}
const k = new K()
console.log(k.mk()()(4))
const kh: F = k.mk()()
console.log(kh(5))

// one literal returns a closure, the other a declared function, and
// the second call lands in a const, a parameter and a callback
function inc(x: number): number {
  return x + 1
}
function mix(b: boolean): () => F {
  let m = 3
  if (b) return () => (x) => x + m
  return () => inc
}
const m1: F = mix(true)()
const m2: F = mix(false)()
console.log(m1(1), m2(1))
console.log(use(mix(true)()), use(mix(false)()))
console.log([1, 2].map(mix(true)()).join(","), [1, 2].map(mix(false)()).join(","))
