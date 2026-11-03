// An `any` argument into a `number` / `boolean` parameter binds the
// value as passed (§10.2.1.3): the annotation converts nothing, so a
// string stays a string in the body. An argument of the parameter's
// own kind runs the body as before, and a parameter with a default
// still takes the default for `undefined`.

function f(x: number) {
  console.log(typeof x, x, x + 1)
}
const anyv: any = "5"
f(anyv)
const n: any = 41
f(n)
const nul: any = null
f(nul)

function half(x: number): number {
  return x / 2
}
const h: any = 9
const hs: any = "8"
console.log(half(h), half(hs), half(3))

function neg(b: boolean): string {
  return typeof b + " " + (b ? "yes" : "no")
}
const t: any = true
const one: any = 1
const empty: any = ""
console.log(neg(t), neg(one), neg(empty), neg(false))

function dflt(x: number = 10): number {
  return x + 1
}
const u: any = undefined
const two: any = 2
console.log(dflt(u), dflt(two), dflt())

function mixed(s: string, k: number, b: boolean): string {
  return [typeof s, s, typeof k, k, typeof b, b].join(" ")
}
const a1: any = "a"
const a2: any = "3"
const a3: any = 0
console.log(mixed(a1, a2, a3))
console.log(mixed(a1, two, t))

function sum(xs: any[]): number {
  let acc = 0
  for (const v of xs) acc = acc + half(v)
  return acc
}
console.log(sum([2, 4, 6]), sum([2, "4"]))

function inc(i: number): number {
  return i + 1
}
let total = 0
const steps: any = 3
for (let i = 0; i < steps; i++) total = inc(total)
console.log(total, inc(steps))
