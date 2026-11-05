// a type parameter declared with a constraint may stand for another
// one: `U extends T` returned where the signature returns `T` fits
const first: <T, U extends T>(x: T, u: U) => T = (x, u) => u
console.log(first(1, 2), first("a", "b"))

const all: <T, U extends T>(x: T, u: U) => T[] = (x, u) => [u, u]
console.log(all(0, 1).length, all("a", "b")[0])

function run(f: <T, U extends T>(x: T, u: U) => T, n: number): number {
  return f(n, n + 1) * 10
}
console.log(run((x, u) => u, 4))
