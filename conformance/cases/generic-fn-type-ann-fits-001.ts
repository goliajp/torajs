// a function that returns what a generic function type promises for
// every `T` fits a slot of that type: a binding's initializer and a
// call's argument
const id: <T>(x: T) => T = x => x
console.log(id(1), id("a"), id(true))

let flip = false
const pick: <T>(a: T, b: T) => T = (a, b) => (flip ? a : b)
console.log(pick(1, 2), pick("x", "y"))
flip = true
console.log(pick(3, 4))

function apply(cb: <T>(x: T) => T, v: number): number {
  return cb(v) + 1
}
console.log(apply(x => x, 3))
console.log(apply(function (x) { return x }, 4))

function choose(f: <T>(a: T, b: T) => T, s: string): string {
  return f(s, "other") + f("a", s)
}
console.log(choose((a, b) => (a < b ? a : b), "m"))
