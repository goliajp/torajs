// An arrow function whose return annotation is a union is still read
// as an arrow function, whatever the arms name.
type F = (x: number) => number
const f: F = (x) => x + 1
const fu: F | undefined = (x) => x + 2
const get = (): F | undefined => fu
console.log(get()!(1))
const get2 = (b: boolean): F | null => (b ? f : null)
console.log(get2(true)!(1), get2(false))
const pick = (b: boolean): number | string | undefined => (b ? 1 : undefined)
console.log(pick(true), pick(false))
const t = true ? (x: number): number => x : null
console.log(t!(3))
