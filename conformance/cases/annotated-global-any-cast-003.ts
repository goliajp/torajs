// A top-level binding annotated with a function type and initialized
// with an assertion of an `any` value holds that value as is
// (§14.3.1.2): a call of it from a function body calls whatever it
// holds — an arrow, a bound function — with the arguments given.

const g: any = (x: number) => x + 1
const b: any = Math.max.bind(null, 7)
const f: (n: number) => number = g as any
const h: (n: number) => number = b as (n: number) => number

function go(): void {
  console.log(f(3), h(3), h(9))
  console.log([1, 2].map(f).join(','), typeof h)
}
go()
