const base = { x: 1, y: 2 }
function id<T>(t: T): T { return t }
const b2 = id<typeof base>({ x: 5, y: 6 })
console.log(b2.x + b2.y)
class Holder {
  pt: typeof base = { x: 0, y: 0 }
  set(p: typeof base): number { this.pt = p; return this.pt.x * 10 + this.pt.y }
}
const hh = new Holder()
console.log(hh.set({ x: 3, y: 4 }))
const list: Array<typeof base> = [base, { x: 7, y: 8 }]
console.log(list.map((p) => p.x).join(","))
const fns: (typeof id)[] = []
console.log(fns.length)
