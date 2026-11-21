// An index key cut from a string with a code unit past Latin-1, written
// on Object.prototype, shows through a hole of an any[].
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 5
a[0] = 0
console.log(rd(a, 3))
const k = ("€3" + process.argv.length).slice(1, 2)
;(Object.prototype as any)[k] = "w"
console.log(k, rd(a, 3), a[3], rd(a, 4))
