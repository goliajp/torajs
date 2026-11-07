// An `any` argument into a `bigint` parameter binds the value as passed
// (§10.2.1.3): the annotation converts nothing, so a string stays a
// string and `undefined` stays `undefined` in the body, where a
// caller-side ToBigInt would throw a TypeError. A bigint argument still
// runs the typed body.

function show(x: bigint) {
  return typeof x + " " + String(x)
}
const vals: any[] = [5n, "7", undefined, null, 3, true, 12345678901234567890123n]
for (const v of vals) console.log(show(v))

const big: any = 12n
const str: any = "3"
const num: any = 4
const und: any = undefined

function sq(x: bigint): bigint {
  return x * x
}
let acc = 0n
for (let i = 0; i < 1000; i++) acc += sq(big)
console.log(String(acc))

function tag(x: bigint) {
  return typeof x === "bigint" ? "big " + (x + 1n) : "other " + String(x)
}
console.log(tag(big), tag(str), tag(und), tag(0n))

function pair(x: bigint, y: string) {
  return typeof x + ":" + typeof y + ":" + String(x) + y
}
console.log(pair(big, str), pair(num, str), pair(5n, "k"))

function two(x: bigint, y: bigint) {
  return typeof x + typeof y
}
console.log(two(1n, str), two(str, 2n), two(big, big))

function ident(x: bigint) {
  return x
}
const r: any = ident(str)
console.log(typeof r, r)
console.log(typeof ident(big), String(ident(big)))

class C {
  m(x: bigint) {
    return typeof x
  }
}
const c = new C()
console.log(c.m(str), c.m(und), c.m(4n))

class Box {
  v: any
  constructor(x: bigint) {
    this.v = x
  }
}
console.log(typeof new Box(str).v, typeof new Box(big).v)

const arrow = (a: bigint) => typeof a
console.log(arrow(str), arrow(und), arrow(9n))

function sy(x: symbol) {
  return typeof x
}
console.log(sy(str), sy(und), sy(Symbol("q")))
