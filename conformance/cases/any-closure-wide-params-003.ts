// Defaults on the ninth and the twentieth of twenty parameters apply
// when a call through `any` leaves them out.

const f: any = (
  a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number,
  j: number = 90, k: number = 0, l: number = 0, m: number = 0, n: number = 0, o: number = 0,
  p: number = 0, q: number = 0, r: number = 0, s: number = 0, t: number = 0, u: number = 200,
) => `${a} ${i} ${j} ${k} ${u}`
console.log(f(1, 2, 3, 4, 5, 6, 7, 8))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20))
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, undefined, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, undefined))
