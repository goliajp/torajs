// A top-level binding annotated with an object type or an array of one,
// initialized with an assertion of an `any` value, holds that value as
// is: neither the annotation nor `as` converts anything (§14.3.1.2,
// §13.5). A function body that reads the binding and hands it to a
// parameter of the declared type sees the parsed objects, not a layout.

interface Foo { v: number }
class P { constructor(public v: number) {} twice(): number { return this.v * 2 } }

const n = process.argv.length > 100 ? 0 : 4
const src: Foo[] = []
for (let i = 0; i < n; i++) src.push({ v: i + 1 })
const text = JSON.stringify(src)

function sum(xs: Foo[]): number {
  let t = 0
  for (let i = 0; i < xs.length; i++) t += xs[i].v
  return t
}
function one(x: Foo): number { return x.v * 10 }
function useP(p: P): number { return p.twice() + p.v }

const all: Foo[] = JSON.parse(text) as any
const first: Foo = JSON.parse(text)[0] as Foo
const odd: Foo[] = JSON.parse('[{"v":"a"},{"w":1},7]') as any
const raw: any = new P(5)
const p1: P = raw as any
const p2: P = raw as P

function go(): void {
  console.log(sum(all), one(first), all.length, all[2].v)
  console.log(sum(odd), odd.length)
  console.log(useP(p1), useP(p2), p1 instanceof P, p1 === p2)
}
go()
