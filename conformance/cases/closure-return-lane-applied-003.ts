// One literal of a `() => F` return returns a capturing closure, the
// other a declared function. What a second call hands out lands in
// every kind of place a function value can: each must read it in the
// one repr both arms answer in.
type F = (x: number) => number

function inc(x: number): number {
  return x + 10
}
function mix(b: boolean): () => F {
  let m = 3
  if (b) return () => (x) => x + m
  return () => inc
}
function use(p: F): number {
  return p(1)
}

// an annotated binding assigned later
let h: F = inc
h = mix(false)()
console.log(h(1))
h = mix(true)()
console.log(h(1))

// an unannotated const, handed on to a typed parameter
const u1 = mix(false)()
const u2 = mix(true)()
console.log(use(u1), use(u2), u1(2), u2(2))
// a typed parameter nothing but such a const hands the value to
function take(p: F): number {
  return p(5)
}
const t1 = mix(false)()
const t2 = mix(true)()
console.log(take(t1), take(t2))

// an unannotated let, rebound
let r = mix(true)()
console.log(r(1))
r = mix(false)()
console.log(r(1))

// returned from an annotated and from an unannotated function
function viaRet(b: boolean): F {
  return mix(b)()
}
function viaBare(b: boolean) {
  return mix(b)()
}
console.log(viaRet(true)(1), viaRet(false)(1), use(viaBare(true)), use(viaBare(false)))

// array elements, object fields, a map
const xs: F[] = [mix(true)(), mix(false)()]
console.log(xs[0](1), xs[1](1))
const o: { f: F } = { f: mix(false)() }
console.log(o.f(1))
const fs: F[] = []
fs.push(mix(true)())
fs.push(mix(false)())
console.log(fs.map((f) => use(f)).join(","))
const byName = new Map<string, F>()
byName.set("a", mix(true)())
byName.set("b", mix(false)())
console.log(byName.get("a")!(1), byName.get("b")!(1))

// an untyped parameter, a generic identity, an arrow's parameter, a method
function bare(p) {
  return p(1)
}
function id<T>(v: T): T {
  return v
}
const use2 = (p: F) => p(2)
class C {
  run(p: F): number {
    return p(3)
  }
}
const c = new C()
console.log(bare(mix(true)()), bare(mix(false)()))
console.log(id(mix(true)())(1), id(mix(false)())(1))
console.log(use2(mix(true)()), use2(mix(false)()))
console.log(c.run(mix(true)()), c.run(mix(false)()))
