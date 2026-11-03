// Arithmetic on a `number` read past the end is ToNumber(undefined) = NaN,
// whatever path carries the value to the operation.
function fill(n: number): number[] {
  const xs: number[] = []
  for (let i = 0; i < n; i++) xs.push(i * 1.5)
  return xs
}
const xs = fill(3)
console.log(xs[9] + 1, Number.isNaN(xs[9] + 1))
console.log(-xs[9], Number.isNaN(-xs[9]))
console.log(+xs[9], Number.isNaN(+xs[9]))
console.log(xs[9] % 2, xs[9] ** 2, Math.sqrt(xs[9]))
const inc = (x: number) => x + 1
console.log(inc(xs[9]), typeof inc(xs[9]))
const m = new Map<string, number>()
m.set("a", 1)
const miss = m.get("b")
console.log(miss, (miss as number) + 1, (miss as number) * 2)
;[xs[9]].forEach((v) => console.log(v + 1, v))
const sum = xs[9] + xs[8]
console.log(sum, sum === sum, typeof sum)
// the reads above print NaN even if a result kept the sentinel's bits;
// an element or Map read compares the bits at run time, so a result
// stored and read back answers undefined if arithmetic left it unquieted
const ys: number[] = [xs[9] + 1, -xs[9], +xs[9], xs[9] % 2, xs[9] ** 2, Math.sqrt(xs[9]), inc(xs[9])]
console.log(ys[0], ys[1], ys[2], ys[3], ys[4], ys[5], ys[6])
m.set("c", xs[9] * 1)
m.set("d", (miss as number) - 0)
console.log(m.get("c"), m.get("d"))
