// An index key spelled by a substring view, written on Object.prototype,
// shows through a hole of an any[].
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 5
a[0] = 0
console.log(rd(a, 3))
const k = ("x3" + process.argv.length).slice(1, 2)
;(Object.prototype as any)[k] = "s"
console.log(k, rd(a, 3), a[3], rd(a, 2))
