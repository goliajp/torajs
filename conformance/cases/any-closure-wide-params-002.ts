// A twelve-parameter function reached through `any` with fewer and
// more arguments than it declares: missing ones bind undefined and
// `arguments.length` is the count the call passed.

const f: any = function (a: any, b: any, c: any, d: any, e: any, g: any, h: any, i: any, j: any, k: any, l: any, m: any) {
  return [arguments.length, a, h, i, j, k, l, m].map((v) => String(v)).join(",")
}
console.log(f(1, 2, 3))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15))
const g: any = (a: any, b: any, c: any, d: any, e: any, f2: any, h: any, i: any, j: any, k: any, l: any, m: any) =>
  [a, i, j, m].map((v) => typeof v).join(" ")
console.log(g(1))
console.log(g(1, 2, 3, 4, 5, 6, 7, 8, 9))
console.log(g(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
