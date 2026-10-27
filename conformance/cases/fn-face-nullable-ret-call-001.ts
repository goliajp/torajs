// A call's result typed a nullable function of another face, called at
// once behind `!`, keeps the face of the function it holds.
type F = (x: number) => number
type G = (x: number) => unknown
const f: F = (x) => x + 1
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
console.log(getG()!(1))
function getG2(): G | undefined {
  return f
}
console.log(getG2()!(2))
let on = false
function maybe(): G | undefined {
  return on ? fu : undefined
}
try {
  maybe()!(1)
} catch (e) {
  console.log(e instanceof TypeError)
}
on = true
console.log(maybe()!(3))
