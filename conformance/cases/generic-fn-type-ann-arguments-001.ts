// a function expression that reads `arguments` carries a hidden
// argument slot; its written parameters still line up with the
// signature's
const firstOf: <A, B>(a: A, b: B) => A = function (a, b) {
  void arguments
  return a
}
console.log(firstOf(1, "x"), firstOf("y", 2))

const count: <A>(a: A) => A = function (a) {
  console.log(arguments.length)
  return a
}
console.log(count(7))

function apply(cb: <A, B>(a: A, b: B) => A, v: number): number {
  return cb(v, "s") + 1
}
console.log(apply(function (a, b) { void arguments; return a }, 3))
