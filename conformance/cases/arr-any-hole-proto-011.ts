// Index properties put on a builtin prototype through Object.assign,
// Object.defineProperties, Reflect.set, __defineGetter__ and an index
// getter defined on Array.prototype show through the holes of an any[].
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 8
a[0] = "a0"
a[7] = "a7"
function row(): string {
  let s = ""
  for (let i = 0; i < 8; i = i + 1) s += String(rd(a, i)) + " "
  return s
}
// the rows go into a string, since an array would itself see the keys
let out = row() + "\n"
Object.assign(Object.prototype, { 1: "assign" })
out += row() + "\n"
Object.defineProperties(Object.prototype, {
  "2": { value: "props", writable: true, configurable: true },
})
out += row() + "\n"
Reflect.set(Object.prototype, "3", "reflect")
out += row() + "\n"
;(Object.prototype as any).__defineGetter__("4", function (this: any) {
  return this === a ? "getter" : "other"
})
out += row() + "\n"
Object.defineProperty(Array.prototype, "5", {
  get(this: any) {
    return this === a ? "arr-getter" : "other"
  },
  configurable: true,
})
out += row() + "\n"
console.log(out)
console.log(a[1], a[2], a[3], a[4], a[5], a[6], 5 in a, Array.prototype.length)
