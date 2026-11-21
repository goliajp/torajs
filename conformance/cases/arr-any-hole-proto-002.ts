// An index on Array.prototype shows through a hole of an any[]; once the
// prototype's length drops to 0 the hole reads undefined again.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = 10
a[3] = 13
console.log(rd(a, 2), rd(a, 1))
;(Array.prototype as any)[2] = "q"
console.log(rd(a, 2), rd(a, 1), a[2], 2 in a)
;(Array.prototype as any).length = 0
console.log(rd(a, 2), a[2], 2 in a)
