// A nullable function value handed to a nullable slot of another face
// through a return or a field store keeps its own face when called.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
const h = getG()
console.log(h!(1))
class K {
  g: G | undefined = undefined
}
const k = new K()
k.g = fu
console.log(k.g!(1))
const none: F | undefined = undefined
k.g = none
console.log(k.g === undefined)
