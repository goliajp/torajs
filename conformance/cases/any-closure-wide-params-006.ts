// A class method with nine parameters called on an instance seen as
// `any`.

class P {
  k = 3
  m(a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number, j: number): string {
    return `${this.k * a} ${i} ${j}`
  }
  static s(a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number, j: number): number {
    return a + j
  }
}
const p = new P() as any
console.log(p.m(1, 2, 3, 4, 5, 6, 7, 8, 9))
console.log(p.m(1, 2, 3, 4, 5, 6, 7, 8))
const C = P as any
console.log(C.s(1, 2, 3, 4, 5, 6, 7, 8, 9))
