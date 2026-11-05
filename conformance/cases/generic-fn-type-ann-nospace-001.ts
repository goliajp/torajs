// `:<T>` with no space reads as a generic function type in an
// annotation, while `<` keeps meaning less-than and a prefix type
// assertion in expressions
function f(cb:<T>(x: T) => T, n: number) {
  return cb(n);
}
console.log(f(x => x, 5))
let g:<T>(x: T) => T = x => x
console.log(g(6))
const a = 1, c = 2
const lt = a <c
console.log(lt, a<c ? "yes" : "no")
const v: any = 8
const w = <number>v
console.log(w + 1)
console.log(String(f).replace(/\s+/g, " "))
