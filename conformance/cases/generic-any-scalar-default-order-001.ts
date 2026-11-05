// A generic function whose scalar parameter takes an `any` argument
// runs that parameter's default, and every default after it, once and
// in parameter order; an omitted argument whose default yields an
// `any` value binds that value; a hidden arguments slot does not shift
// which parameter the `any` argument lands on.

let n = 0
function bump(): number {
  n = n + 1
  return n
}
function cnt(): any {
  n++
  return undefined
}
const u: any = undefined
const s: any = "4"

function order<T>(t: T, x: number = bump(), y: number = n): string {
  return t + ":" + x + "," + y + ":" + typeof y
}
console.log(order(1, u))
console.log(order("a", s))
console.log(order(true, u, 40))
console.log(order(2, 7))

n = 0
function once<T>(t: T, x: number = cnt()): string {
  return n + ":" + x
}
console.log(once(1))
console.log(once(1, u))
console.log(once(1, s))

function slot<T>(x: number, t: T, y: string = "d"): string {
  return typeof x + ":" + typeof arguments[0] + ":" + t + ":" + y + ":" + typeof y
}
const w: any = 7
console.log(slot(s, 1, w))
console.log(slot(s, 1))
console.log(slot(3, 1))
