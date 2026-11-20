// A hole of an Array subclass instance read as any[].
class X extends Array<any> {}
function rd(a: any[], i: number): any {
  return a[i]
}
const x: any[] = new X()
x.length = 4
x[0] = "x0"
x[3] = "x3"
console.log(rd(x, 1), rd(x, 3), x[2], x.length, x instanceof X)
;(Object.prototype as any)[1] = "op"
console.log(rd(x, 1), x[2])
