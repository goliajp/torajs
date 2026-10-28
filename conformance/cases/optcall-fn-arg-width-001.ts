// An optional call of a top-level function that is never nullish
// hands its arguments to the function's parameters like a plain call:
// a fractional argument there widens a parameter every plain call
// fills with an integer.
function twice(x: number): number {
  return x * 2
}
function sum(a: number, b: number): number {
  return a + b
}
function label(n: number, s: string): string {
  return s + ':' + n
}
let acc = 0
for (let i = 0; i < 3; i++) acc += twice(i)
console.log(acc, twice?.(1.5), twice(4))
console.log(sum(1, 2), sum?.(0.25, 2), sum?.(3, -0.5))
console.log(label(7, 'a'), label?.(2.75, 'b'))
const r = twice?.(0.1)
console.log(r, typeof r)
