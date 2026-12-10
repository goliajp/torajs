// A function's own binding that holds an `any` value under a scalar or
// heap-array annotation is no global: a top-level binding of the same
// name keeps its own declared type in other function bodies, so storing
// a string into it, reading it into a `string` slot, or calling a string
// method on its element is accepted (§14.3.1.2 binds each in its own
// scope).

let n: string = "a"
let m: any = JSON.parse('"hello"')
const ds: any[] = ["abc"]

function f(): void {
  const n: number = JSON.parse("5")
  const m: number = JSON.parse("6")
  const ds: Date[] = [JSON.parse('"x"')]
  console.log(typeof n, n, typeof m, m, typeof ds[0], ds.length)
}
function h(): void { n = "b" }
function g(): string { const s: string = m; return s.toUpperCase() }
function k(): string { return ds[0].toUpperCase() }

f()
h()
console.log(n, g(), k())
