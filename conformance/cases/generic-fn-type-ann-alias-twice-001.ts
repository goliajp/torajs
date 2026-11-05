// an alias of a generic function type used twice in one signature:
// each use binds its own type parameter
type Id = <T>(x: T) => T

function both(g: Id, h: Id): string {
  return `${g(1)} ${h("two")} ${g(true)}`
}
console.log(both(x => x, y => y))

const pair: (g: Id, h: Id) => number = (g, h) => g(3) + h(4)
console.log(pair(x => x, x => x))
