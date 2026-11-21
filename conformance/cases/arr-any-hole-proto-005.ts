// A re-parented any[] reads its holes through the new prototype, a plain
// object or a Proxy.
function rd(a: any[], i: number): any {
  return a[i]
}
const a: any[] = []
a.length = 3
a[0] = 0
console.log(rd(a, 1))
Object.setPrototypeOf(a, { 1: "u" })
console.log(rd(a, 1), rd(a, 2), a[1])
const b: any[] = []
b.length = 3
b[2] = 2
Object.setPrototypeOf(
  b,
  new Proxy(
    {},
    {
      get(t: any, k: any) {
        return k === "0" ? "px" : undefined
      },
    },
  ),
)
console.log(rd(b, 0), rd(b, 1), b[2])
