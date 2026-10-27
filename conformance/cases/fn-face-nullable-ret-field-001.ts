// A call's result typed a nullable function of another face stored in
// a field: a class field, an object literal's field with and without an
// annotation, and a field read through a non-null receiver.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
class K {
  g: G | undefined = undefined
}
const k = new K()
k.g = getG()
console.log(k.g!(1))
const o = { g: getG() }
console.log(o.g!(2))
const p: { g: G | undefined } = { g: getG() }
console.log(p.g!(3))
const q: { g: G | undefined } | undefined = { g: fu }
console.log(q!.g!(4))
console.log(q?.g!(5))
