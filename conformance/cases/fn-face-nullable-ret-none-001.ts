// A call's result typed a nullable function that holds `undefined` or
// `null`, called at once behind `!`, throws a TypeError, whether or
// not some function returns a value of another face.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
function none(): G | undefined {
  return undefined
}
function nothing(): F | null {
  return null
}
try {
  none()!(1)
} catch (e) {
  console.log(e instanceof TypeError)
}
try {
  nothing()!(1)
} catch (e) {
  console.log(e instanceof TypeError)
}
console.log(getG()!(1))
