// An object-literal method with nine parameters that reads `this`,
// called through an `any` receiver.

const o: any = {
  base: 100,
  sum(a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number, j: number) {
    return this.base + a + b + c + d + e + g + h + i + j * 1000
  },
}
console.log(o.sum(1, 2, 3, 4, 5, 6, 7, 8, 9))
console.log(o.sum(9, 8, 7, 6, 5, 4, 3, 2, 1))
const other: any = { base: 1, sum: o.sum }
console.log(other.sum(1, 1, 1, 1, 1, 1, 1, 1, 1))
