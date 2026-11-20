// A getter under an index key on Object.prototype runs with the array as
// this; a setter alone reads undefined.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = "a0"
a[3] = "a3"
Object.defineProperty(Object.prototype, "1", {
  get(this: any) {
    return this === a ? "self:" + this.length : "other"
  },
  configurable: true,
})
Object.defineProperty(Object.prototype, "2", {
  set(v: any) {},
  configurable: true,
})
console.log(rd(a, 1), rd(a, 2), a[1], a[2])
