// An `any` argument for a `number` / `string` / `boolean` parameter of
// a generic function binds as passed: the call compiles, and the
// parameter holds the value the argument holds.

function gen<T>(x: number, t: T): string {
  return typeof x + ":" + (x + 1) + ":" + t
}
function flag<T>(b: boolean, t: T): T {
  console.log(typeof b, b ? "yes" : "no")
  return t
}
function label<T>(s: string, t: T): string {
  return typeof s + ":" + s + ":" + t
}
const anyv: any = "4"
const anyz: any = 0
console.log(gen(anyv, 1))
console.log(gen(3, "a"))
console.log(gen(anyz, true))
console.log(flag(anyz, 9))
console.log(flag(true, "z"))
console.log(label(anyz, 2))
console.log(label("s", 3))
