// An element of a typed array whose alias escaped into the `any` world,
// passed to a `number` parameter with a literal default, is bound as
// passed (§10.2.1.3); only `undefined` takes the default.

const d: number[] = [1, 2, 3, 4]
const x: any = d
x[1] = "s"
x[2] = null
x[0] = undefined
function f(v: number = 7): string {
  return typeof v + ":" + v
}
console.log(f(d[1]), f(d[2]), f(d[0]), f(d[3]))
