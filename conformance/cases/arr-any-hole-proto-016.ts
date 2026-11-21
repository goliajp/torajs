// A hole read sees an index getter that Object.defineProperty puts on Array.prototype.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 4
a[0] = "a0"
console.log(rd(a, 1), rd(a, 2))
Object.defineProperty(Array.prototype, "1", { get() { return "w" }, configurable: true })
console.log(rd(a, 1), rd(a, 2))
