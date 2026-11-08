// `call`, `apply` and a spread call of a twelve-parameter closure
// held in `any`.

const f: any = (a: any, b: any, c: any, d: any, e: any, g: any, h: any, i: any, j: any, k: any, l: any, m: any) =>
  [a, b, i, j, l, m].join(",")
const arr12 = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
console.log(f.call(null, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
console.log(f.apply(null, arr12))
console.log(f(...arr12))
console.log(f(...arr12.slice(0, 9)))
console.log(f.apply(null, [1, 2]))
