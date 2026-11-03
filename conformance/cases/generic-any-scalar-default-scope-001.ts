// A generic function whose scalar parameter with a literal default
// takes an `any` argument reads, in its other defaults, the bindings
// the parameter list sees (an enclosing function's local over a global
// of the same name, a global over a body local of the same name), and
// runs them in parameter order next to a default only the caller can
// run.

let k = 100
function outer(): string {
  let k = 5
  function g<T>(t: T, x: number = 1, y: number = k): string {
    return [x, y].join()
  }
  const u: any = undefined
  return g(1, u) + " " + g(1, 2) + " " + g(1, u, 3)
}
console.log(outer())

function top<T>(t: T, x: number = k - 99, y: number = k): string {
  let k = 0
  return [x, y, k].join()
}
const u: any = undefined
console.log(top(1, u), top(1, 2))

let log: string[] = []
function a(): number {
  log.push("a")
  return 1
}
function h<T>(
  t: T,
  w: number = 1,
  x: number = a(),
  y: number = (() => {
    log.push("c")
    return 3
  })(),
): string {
  return [x, y].join()
}
console.log(h(1, u), log.join())
