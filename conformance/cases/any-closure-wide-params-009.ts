// Eight fixed parameters and a rest, called through `any` with twelve
// arguments and with six.

const f: any = (a: number, b: number, c: number, d: number, e: number, g: number, h: number, i: number, ...rest: number[]) =>
  `${a} ${i} [${rest.join(",")}] ${rest.length}`
console.log(f(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
console.log(f(1, 2, 3, 4, 5, 6))
const g: any = (a: any, b: any, c: any, d: any, e: any, g2: any, h: any, i: any, j: any, ...rest: any[]) =>
  `${a} ${j} [${rest.join(",")}]`
console.log(g(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12))
console.log(g(1, 2, 3, 4, 5, 6, 7, 8))
