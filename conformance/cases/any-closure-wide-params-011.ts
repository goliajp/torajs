// Class methods with six and with ten parameters that read
// `arguments`, called on an instance seen as `any` with fewer and
// more arguments than they declare.

class Q {
  six(a: any, b: any, c: any, d: any, e: any, f: any) {
    return `${arguments.length} ${a} ${f} ${arguments[6]}`
  }
  ten(a: any, b: any, c: any, d: any, e: any, f: any, g: any, h: any, i: any, j: any) {
    return `${arguments.length} ${a} ${i} ${j} ${arguments[10]}`
  }
}
const q = new Q() as any
console.log(q.six(1, 2))
console.log(q.six(1, 2, 3, 4, 5, 6, 7))
console.log(q.ten(1, 2, 3))
console.log(q.ten(1, 2, 3, 4, 5, 6, 7, 8, 9))
console.log(q.ten(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11))
