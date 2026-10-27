// A class method's return and parameter slots reached both through
// `super.m(...)`, which desugars to a call by name, and through member
// calls that stay member calls until lowering (an unrelated class
// declares the same method name): the by-name call is not every use, so
// a plain closure the method hands to an annotated binding, and a
// closure a member call hands to the parameter, keep their own lanes.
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
  app(g: () => F): number {
    return g()(3)
  }
}
class J {
  mix(b: boolean): () => F {
    return () => inc
  }
  app(g: () => F): number {
    return 7
  }
}
class S extends K {
  run(b: boolean): number {
    if (b) return super.mix(true)()(1)
    return 0
  }
  go(b: boolean): number {
    if (b) return super.app(() => f)
    return 0
  }
}
const k = new K()
const j = new J()
console.log(j.mix(false)()(1), j.app(() => inc))
console.log(new S().run(false), new S().go(false))
const h: F = k.mix(false)()
console.log(h(1))
console.log(k.app(() => inc))
console.log(k.mix(false)()(5))
