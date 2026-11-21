// A hole read sees an index getter that __defineGetter__ puts on Object.prototype.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = "a0"
console.log(rd(a, 1), rd(a, 2))
;(Object.prototype as any).__defineGetter__("1", function () { return "w" })
console.log(rd(a, 1), rd(a, 2))
