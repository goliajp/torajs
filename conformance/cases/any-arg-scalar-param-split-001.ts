// A call passing `any` values to `number` / `boolean` / `string`
// parameters picks its body by what each value holds: numbers,
// booleans and strings run the typed body, anything else the body
// that takes the parameter as passed. Both must answer alike for
// every encoding: int32, double, -0, NaN, the two booleans, and the
// values of other kinds.

function idx(i: number): number {
  let s = 0
  for (let k = 0; k < i && k < 50; k++) s += k
  return s
}
const vals: any[] = [3, 2.5, -0, NaN, "4", null, undefined, true, 1e300, -7]
for (const v of vals) console.log(String(idx(v)))

function sign(x: number): string {
  return Object.is(x, -0) ? "-0" : typeof x + ":" + x
}
for (const v of vals) console.log(sign(v))

function pick(b: boolean, x: number, s: string): string {
  return (b ? "T" : "F") + "/" + typeof b + "/" + (x + 1) + "/" + s.length
}
const bs: any[] = [true, false, 0, 1, "", "x", null]
for (const b of bs) console.log(pick(b, vals[0], "abc"))
console.log(pick(bs[0], vals[4], "abc"))
const tail: any = "hello"
const short: any = "hi"
console.log(pick(bs[1], vals[1], tail), pick(bs[1], vals[1], short))

let seen = 0
function note(x: number): void {
  seen += typeof x === "number" ? x : 100
}
for (const v of [1, 2, "3"] as any[]) note(v)
console.log(seen)

function ratio(a: number, b: number): any {
  return a / b
}
const p: any = 7
const q: any = 2
const r: any = "2"
console.log(ratio(p, q), ratio(p, r), ratio(1, q))
