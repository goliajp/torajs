// A `const` of a function type that admits `undefined` or `null`,
// initialized by the literal, still reads as that literal once its value
// moves into another binding, a class field or an object field.
type G = (x: number) => unknown
const e: G | undefined = undefined
console.log(e === undefined, typeof e)
let f: G | undefined = e
console.log(f === undefined, typeof f)
const z: G | null = null
let y: G | null = z
console.log(y === null, typeof y)

class K {
  g: G | undefined = (x) => x
}
const k = new K()
k.g = e
console.log(k.g === undefined, typeof k.g)
const o: { g: G | undefined } = { g: e }
console.log(o.g === undefined)

function main() {
  const d: G | undefined = undefined
  let b: G | undefined = d
  console.log(b === undefined, typeof b)
  k.g = d
  console.log(k.g === undefined)
  b = (x) => x + 1
  console.log(b!(1))
}
main()
