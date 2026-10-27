// A nullable function of another face read out of a call's result and
// handed on: as a return value, as an argument, as the call returned.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getG(): G | undefined {
  return fu
}
function useIt() {
  return getG()!(1)
}
console.log(useIt())
function use(g: G | undefined) {
  return g!(2)
}
console.log(use(getG()))
function pass(): G | undefined {
  return getG()
}
console.log(pass()!(3))
