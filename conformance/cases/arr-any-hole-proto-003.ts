// An index key on Object.prototype shows through a hole of an any[], and
// a delete of it brings undefined back.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 5
a[0] = 1
a[4] = 5
console.log(rd(a, 3))
;(Object.prototype as any)[3] = "p"
console.log(rd(a, 3), rd(a, 2), a[3])
delete (Object.prototype as any)[3]
console.log(rd(a, 3), a[3])
