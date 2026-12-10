// A binding annotated `Foo[] | null` and initialized with an assertion of
// an `any` value holds that value as is (§14.3.1.2, §13.5): a function
// body that hands it to a `Foo[]` parameter, indexes it, or returns it
// sees the parsed array, not an array layout.

interface Foo { v: number }

const n = process.argv.length > 100 ? 0 : 4
const src: Foo[] = []
for (let i = 0; i < n; i++) src.push({ v: i })
const text = JSON.stringify(src)

function sum(xs: Foo[]): number {
  let t = 0
  for (let i = 0; i < xs.length; i++) t += xs[i].v
  return t
}

const xs: Foo[] | null = JSON.parse(text) as any
function all(): Foo[] { return xs! }
function go(): void {
  xs![0].v = 10
  console.log(sum(xs!), xs?.length, xs![1].v, sum(all()))
}
go()

function local(): void {
  const ys: Foo[] | null = JSON.parse(text) as any
  const get = (): Foo[] => ys!
  console.log(sum(ys!), sum(get()), ys === get())
}
local()
