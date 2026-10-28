// What a second call through a mixed `() => F` return hands out (a
// capturing closure on one arm, a declared function on the other)
// lands in more places: choices, destructuring, untyped literals,
// spread arguments, await, closure captures, class fields, parameter
// defaults, a builtin callback. The declared function keeps its
// identity and its name.
type F = (x: number) => number

function inc(x: number): number {
  return x + 10
}
function mix(b: boolean): () => F {
  let m = 3
  if (b) return () => (x) => x + m
  return () => inc
}
const pick = (b: boolean) => b

// both arms of a conditional and of `??`
const c1: F = pick(true) ? mix(false)() : mix(true)()
const c2: F = pick(false) ? mix(false)() : mix(true)()
const c3 = pick(true) ? mix(false)() : mix(true)()
console.log(c1(1), c2(1), c3(1))
const n1: F = (null as F | null) ?? mix(false)()
const n2: F = (null as F | null) ?? mix(true)()
const n3: F = mix(true)() ?? inc
const n4: F = mix(false)() ?? inc
const n5 = mix(false)() ?? mix(true)()
console.log(n1(1), n2(1), n3(1), n4(1), n5(1))
// beside a declared function, in a binding and in an argument
function use(p: F): number {
  return p(1)
}
const j1: F = pick(true) ? mix(false)() : inc
const j2: F = pick(false) ? mix(true)() : inc
const j3: F = mix(false)() || inc
const j4: F = mix(true)() || inc
console.log(j1(1), j2(1), j3(1), j4(1))
console.log(use(pick(true) ? mix(true)() : inc), use(mix(false)() ?? inc), use(mix(true)() || inc))
// beside a parameter
function either(p: F | null, c: boolean): number {
  const q: F = p ?? mix(c)()
  const r: F = c ? mix(c)() : (p ?? inc)
  return q(1) + r(2)
}
console.log(either(null, true), either(null, false), either(inc, true), either(inc, false))

// unannotated literal destructuring, arrays and objects
const [d1] = [mix(false)()]
const { f: d2 } = { f: mix(true)() }
const ua = [mix(false)(), mix(true)()]
const uo = { a: mix(false)(), b: mix(true)() }
console.log(d1(1), d2(1), ua[0](1), ua[1](1), uo.a(1), uo.b(1))

// a spread argument
function first(...ps: F[]): number {
  return ps[0](1)
}
console.log(first(...[mix(false)()]), first(...[mix(true)()]))

// await of a non-promise value
async function aw(): Promise<number> {
  const a = await mix(false)()
  const b = await mix(true)()
  return a(1) + b(1)
}

// captured by a closure
const cap1 = mix(false)()
const cap2 = mix(true)()
const viaCap = () => cap1(1) + cap2(1)
console.log(viaCap())

// a class field initializer and a parameter default
class K {
  f: F = mix(false)()
  g: F = mix(true)()
}
const k = new K()
function dflt(p: F = mix(true)(), q: F = mix(false)()): number {
  return p(1) + q(1)
}
console.log(k.f(1), k.g(1), dflt())

// a builtin higher-order function
console.log([1, 2].map(mix(false)()).join(","), [1, 2].map(mix(true)()).join(","))

// the declared function itself comes back
console.log(mix(false)() === inc, mix(false)().name === "inc", mix(true)() === inc)
const keep = mix(false)()
console.log(keep === inc, keep.name)

aw().then((v) => console.log("await", v))
