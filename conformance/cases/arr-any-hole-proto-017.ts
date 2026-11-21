// A hole read sees an index key that a numeric member assignment puts on Object.prototype.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = "a0"
console.log(rd(a, 1), rd(a, 2))
;(Object.prototype as any)[1] = "w"
console.log(rd(a, 1), rd(a, 2))
