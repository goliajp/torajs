// A mixed-literal return written as a class method, reached through
// member calls: its plain closure landing in an annotated binding or a
// parameter is called on its own lane, as is a call applied all the
// way down.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}
class K {
  mix(b: boolean): () => F {
    if (b) return () => f
    return () => inc
  }
}
const k = new K()
const h: F = new K().mix(false)()
console.log(h(1))
function use(p: F): number {
  return p(2)
}
console.log(use(k.mix(false)()))
console.log(k.mix(false)()(5))
