// A call inside a generic body to a generic function whose scalar
// parameter takes an `any` argument runs each default once, in the
// callee and in parameter order, for an omitted argument and for one
// the caller wrote as `undefined`.

let n = 0
function bump(): number {
  n++
  return n
}
function cnt(): any {
  n++
  return undefined
}
function two<T>(t: T, x: number = bump(), y: number = cnt()): string {
  return [n, x, y].join()
}
function outer<U>(v: U): string {
  const u: any = undefined
  return two(1, u, undefined)
}
console.log(outer(0))
n = 0
function outer2<U>(v: U): string {
  const u: any = undefined
  return two(v, u)
}
console.log(outer2("a"))
n = 0
function outer3<U>(v: U): string {
  const s: any = "7"
  return two(v, s, undefined) + "|" + two(v, undefined, undefined)
}
console.log(outer3(true))
