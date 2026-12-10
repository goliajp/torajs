// An unannotated top-level binding initialized with an assertion of an
// `any` value another binding also holds keeps that value as is
// (§13.5): a function body that hands it, or `p!`, to a `Foo`
// parameter, or returns it as a `Foo`, sees the shared parsed object.

interface Foo { v: number; w: number }

const n = process.argv.length > 100 ? 0 : 4
const src: Foo[] = []
for (let i = 0; i < n; i++) src.push({ v: i, w: i * 3 + 1 })
const all: any = JSON.parse(JSON.stringify(src))
const raw: any = all[2]

function one(x: Foo): number { return x.v * 100 + x.w }

const p = raw as Foo
function mk(): Foo { return p }
function go(): void {
  raw.w = 77
  console.log(one(p), one(p!), one(mk()), p.w, mk() === raw)
}
go()
