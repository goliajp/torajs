// A hole read sees an index key that Object.assign puts on Object.prototype.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = "a0"
console.log(rd(a, 1), rd(a, 2))
Object.assign(Object.prototype, { 1: "w" })
console.log(rd(a, 1), rd(a, 2))
