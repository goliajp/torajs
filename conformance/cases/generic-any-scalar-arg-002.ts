// An `any` argument for a scalar parameter of a generic function, a
// generic arrow, an async generic and a generic method binds as passed;
// a defaulted parameter still takes its default for `undefined`, and a
// generic call inside a generic body passes its `any` argument on as is.

const anyv: any = "4"
const anyu: any = undefined
function dflt<T>(x: number = 10, t: T): string {
  return typeof x + ":" + (x + 1) + ":" + t
}
console.log(dflt(anyv, 1))
console.log(dflt(anyu, 2))
console.log(dflt(5, 3))
const arrow = <T,>(x: number, t: T): string => typeof x + (x + 1) + t
console.log(arrow(anyv, "!"))
async function ag<T>(x: number, t: T): Promise<string> {
  return typeof x + ":" + (x * 2) + ":" + t
}
ag(anyv, 7).then((s) => console.log(s))
class Box {
  m<T>(x: number, t: T): string {
    return typeof x + "/" + (x + 1) + "/" + t
  }
}
console.log(new Box().m(anyv, 3))
function outer<U>(u: U, a: any): string {
  return gen2(a, u)
}
function gen2<T>(x: number, t: T): string {
  return typeof x + "|" + (x + 1) + "|" + t
}
console.log(outer(5, anyv))
console.log(outer("k", 6))
function idn<T>(x: number, t: T): number {
  return x
}
const r: number = idn(anyv, 0)
console.log(typeof r, r + 1)
