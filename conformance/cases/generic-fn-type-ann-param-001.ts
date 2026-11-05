// a parameter annotated with a generic function type takes any
// function that fits it, and calls it at the types it picks
function apply(cb: <T>(x: T) => T, v: number): number {
  return cb(v)
}
console.log(apply(x => x, 3))
console.log(apply(function <T>(x: T): T { return x }, 4))

function both(f: <A, B>(a: A, b: B) => [B, A], n: number, s: string) {
  const [x, y] = f(n, s)
  return `${x}|${y}`
}
console.log(both((a, b) => [b, a], 7, "q"))

function twice(cb: <T>(x: T) => T[], v: string): number {
  return cb(v).length + cb(1).length
}
console.log(twice(x => [x, x], "z"))
