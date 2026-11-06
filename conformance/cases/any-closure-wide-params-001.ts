// A closure with nine parameters called through `any` with all nine.

const f: any = (a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number, j: number) =>
  a + b * 2 + c * 3 + d * 4 + e * 5 + g * 6 + h * 7 + i * 8 + j * 9
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9))
const s: any = (a: string, b: string, c: string, d: string, e: string, g: string, h: string, i: string, j: string) =>
  [a, b, c, d, e, g, h, i, j].join("-")
console.log(s("a", "b", "c", "d", "e", "f", "g", "h", "i"))
