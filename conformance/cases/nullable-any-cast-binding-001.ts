// A binding annotated `Foo | undefined` and initialized with an
// assertion of an `any` value holds that value as is (§14.3.1.2,
// §13.5): handed to a `Foo` parameter, returned as a `Foo`, written
// through, or read from a closure, it is the parsed object, not a
// layout read at the declared field offsets.

interface Foo { v: number; w: number }

const n = process.argv.length > 100 ? 0 : 4
const src: Foo[] = []
for (let i = 0; i < n; i++) src.push({ v: i, w: i * 3 + 1 })
const all: any = JSON.parse(JSON.stringify(src))

function one(x: Foo): number { return x.v * 100 + x.w }

let p: Foo | undefined = all[2] as any
function mk(): Foo { return p! }
function readGlobal(): string {
  p!.w = 70
  return `${one(p!)} ${one(mk())} ${all[2].w}`
}

function readLocal(): string {
  let q: Foo | undefined = all[1] as any
  const back = (): Foo => q!
  q!.v = 9
  return `${one(q!)} ${one(back())} ${all[1].v} ${JSON.stringify(q)}`
}

console.log(readGlobal())
console.log(readLocal())
console.log(one(p!), p === all[2])
