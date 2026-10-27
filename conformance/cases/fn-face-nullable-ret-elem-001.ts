// A call's result typed a nullable function of another face as an
// array literal's element, with and without an annotation.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
const xs = [getG()]
console.log(xs[0]!(1))
const ys: (G | undefined)[] = [getG()]
console.log(ys[0]!(2))
const h: G | undefined = fu
const zs = [h]
console.log(zs[0]!(3))
