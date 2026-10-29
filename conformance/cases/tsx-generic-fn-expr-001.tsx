// the same generic function expressions in a .tsx file: after function*,
// `<T>` is the generator's type parameter list, not a JSX element, and
// a comment inside `<T /*c*/,>` does not hide the comma of a generic arrow
const ge = function <T>(x: T): T { return x }
console.log(ge(4), ge("q"))
const named = function wrap<A, B extends A[]>(a: A, b: B): number { return b.length + (a ? 1 : 0) }
console.log(named(1, [1, 2]))
const obj = { m: function <K = string>(k: K) { return typeof k } }
console.log(obj.m(1), obj.m("s"))
const gen = function* <T>(xs: T[]) { for (const x of xs) yield x }
console.log([...gen([7, 8])].join())
const id = <T /*c*/,>(x: T) => x
console.log(id(3))
