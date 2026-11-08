"use strict"
// A strict body's tail call of a twelve-parameter `any` closure, with
// three arguments and with nine.

const g: any = (a: any, b: any, c: any, d: any, e: any, f: any, h: any, i: any, j: any, k: any, l: any, m: any) =>
  [a, c, i, j, m].map((v) => String(v)).join(",")
function three(): any {
  return g(1, 2, 3)
}
function nine(): any {
  return g(1, 2, 3, 4, 5, 6, 7, 8, 9)
}
function dyn(n: number): any {
  return n > 0 ? g(n, n, n) : g(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12)
}
console.log(three())
console.log(nine())
console.log(dyn(4))
console.log(dyn(0))
for (let r = 0; r < 3; r++) console.log(three(), nine())
