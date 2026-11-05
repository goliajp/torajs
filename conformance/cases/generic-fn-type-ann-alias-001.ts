// a type alias naming a generic function type
type Id = <T>(x: T) => T
const id: Id = x => x
console.log(id(1), id("a"), id(true))

type Pick2 = <T>(a: T, b: T, first: boolean) => T
const pick: Pick2 = (a, b, first) => (first ? a : b)
console.log(pick(1, 2, false), pick("x", "y", true))

type Wrap = <T>(x: T) => { v: T }
const wrap: Wrap = x => ({ v: x })
console.log(wrap(5).v, wrap("w").v)
