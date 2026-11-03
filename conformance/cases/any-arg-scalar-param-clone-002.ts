// An `any` argument into a `number` / `boolean` parameter binds the
// value as passed (§10.2.1.3) whatever wrote the function: an arrow
// bound to a const, a function declared inside another, one declared
// inside a block, and a user function whose name starts with `__`.

const f = (x: number) => typeof x + ":" + x
const a: any = "5"
console.log(f(a))
const g = (b: boolean) => typeof b + ":" + b
const one: any = 1
console.log(g(one))

function outer(v: any): string {
  function inner(x: number): string {
    return typeof x + ":" + (x + 1)
  }
  return inner(v)
}
console.log(outer("7"), outer(7))

{
  function blockFn(x: number): string {
    return typeof x + ":" + x
  }
  const s: any = "9"
  console.log(blockFn(s))
}

function __mine(x: number, y: boolean): string {
  return [typeof x, x, typeof y, y].join(" ")
}
const n: any = null
const e: any = ""
console.log(__mine(n, e))
const k: any = 4
const t: any = true
console.log(__mine(k, t))
