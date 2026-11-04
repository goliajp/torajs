// in a .tsx file `<T>` after `:` or `=` opens a JSX element, as TS
// reads it for an arrow; the trailing-comma and `extends` spellings
// name a generic function type there
type Id = <T,>(x: T) => T
const id: Id = x => x
console.log(id(1), id("s"))

function apply(cb: <T extends unknown>(x: T) => T, v: number): number {
  return cb(v) * 2
}
console.log(apply(x => x, 21))

const second: <A, B>(a: A, b: B) => B = (a, b) => b
console.log(second(1, "two"))
