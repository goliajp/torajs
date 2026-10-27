// A function of another face returned through a `G | null` slot keeps
// its face when the call's result is called at once.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
function getN(): G | null {
  return fu ?? null
}
console.log(getN()!(1))
const n = getN()
console.log(n!(5))
