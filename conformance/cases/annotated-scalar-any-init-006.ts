// A `number` / `string` / `boolean` binding initialized with a call
// that answers `any` binds the value the call hands back: the
// annotation converts nothing, so a string under `number` stays a
// string and a number under `string` stays a number.

function g(): any {
  return "hi"
}
function h(k: number): any {
  return k > 0 ? k * 2 : "neg"
}

const x: number = g()
console.log(typeof x, x)

const a: number = h(4)
const b: number = h(-1)
console.log(typeof a, a, typeof b, b)

const s: string = h(3)
console.log(typeof s, s)

const flag: boolean = h(0)
console.log(typeof flag, flag)

const xs: any[] = [1, "two", true]
const last: string = xs.pop()
const first: number = xs.shift()
console.log(typeof last, last, typeof first, first)

function inner(): string {
  const v: number = g()
  return typeof v + " " + v
}
console.log(inner())

let m: number = h(5)
m = m + 1
console.log(typeof m, m)
