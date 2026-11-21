// A negative index read off an array held as any reads Object.prototype's
// "-1"; holes stay undefined since no key on it spells an index.
function rdAny(o: any, i: any): any {
  return o[i]
}
const a: any[] = []
a.length = 3
a[0] = 0
;(Object.prototype as any)["-1"] = "x"
const o: any = a
console.log(rdAny(a, -1), o[-1], rdAny(a, 1), o[2], Reflect.get(a, -1))
