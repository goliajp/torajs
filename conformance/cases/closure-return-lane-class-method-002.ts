// A class method whose return sites hand two kinds of closure: one
// capturing a local, one handing back a top-level function. Every use
// of the method is a member call applied all the way down, so both
// arms answer in one repr.
type F = (x: number) => number
function inc(x: number): number {
  return x + 10
}
class K {
  mix(b: boolean): () => F {
    let m = 0.5
    if (b) return () => (x) => x + m
    return () => inc
  }
  nul(b: boolean): () => (x: number) => number | null {
    const u: number | null = null
    if (b) return () => (x) => (x > 0 ? x * 1.5 : u)
    return () => (x) => x - 0.25
  }
}
const k = new K()
console.log(k.mix(true)()(1), k.mix(false)()(1))
console.log(k.mix(true)()(-2.5), k.mix(false)()(0.125))
console.log(k.nul(true)()(2), k.nul(true)()(-1), k.nul(false)()(1))
let acc = 0
for (let i = 0; i < 4; i++) acc += k.mix(i % 2 === 0)()(i + 0.5)
console.log(acc)
class L extends K {}
const l = new L()
console.log(l.mix(true)()(0.25), l.mix(false)()(0.25))
