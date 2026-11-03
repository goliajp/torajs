// A `number` / `string` / `boolean` binding initialized with an
// operator over an `any` value binds what the operator answers: `+`
// concatenates a string operand, `-` of a bigint is a bigint. The
// annotation converts nothing, so the binding keeps that value.

const anyv: any = "5"
const n: number = anyv + 1
console.log(typeof n, n)

const big: any = 7n
const neg: number = -big
console.log(typeof neg, neg)

const num: any = 4
const sum: number = num + 1
const prod: number = num * 3
console.log(typeof sum, sum, typeof prod, prod)

let acc: number = anyv + 2
acc = acc + 1
console.log(typeof acc, acc)

const flag: any = "yes"
const s: string = flag + 0
const b: boolean = flag && true
console.log(typeof s, s, typeof b, b)

function readN(): string {
  return typeof n + " " + n
}
console.log(readN())

function local(x: any): string {
  const m: number = x + 1
  return typeof m + " " + m
}
console.log(local("9"), local(9))
