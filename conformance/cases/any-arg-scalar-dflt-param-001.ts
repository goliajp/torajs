// An `any` argument into a `number` / `boolean` / `string` parameter
// that has a default binds the value as passed (§10.2.1.3); only a
// run-time `undefined` takes the default (§10.2.11), and `null` does
// not.

function dflt(x: number = 10): number {
  return x + 1
}
const s: any = "5"
const nul: any = null
const t: any = true
const u: any = undefined
const four: any = 4
console.log(dflt(s), dflt(nul), dflt(t), dflt(u), dflt(four), dflt(), dflt(2))

function bdf(b: boolean = false): string {
  return typeof b + ":" + b
}
const one: any = 1
console.log(bdf(one), bdf(s), bdf(u), bdf(nul), bdf(t), bdf())

function sdf(v: string = "dd"): string {
  return typeof v + ":" + v
}
console.log(sdf(four), sdf(nul), sdf(u), sdf(s), sdf())

function frac(x: number = 1.5, y: number = 2): string {
  return typeof x + ":" + x + " " + typeof y + ":" + y
}
console.log(frac(u, s), frac(s, u), frac(u, u), frac(four))

function longStr(v: string = "a default longer than a short string"): string {
  return typeof v + ":" + v
}
console.log(longStr(u), longStr(four))
