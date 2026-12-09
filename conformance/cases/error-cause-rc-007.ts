// short string and heap string causes: a loop that drops every Error, then Errors kept and their causes read
const n = process.argv.length > 2 ? Number(process.argv[2]) : 1000
let s = 0
for (let i = 0; i < n; i++) {
  const e1 = new Error("m", { cause: "s" + (i % 10) })
  const e2 = new Error("m", { cause: "h".repeat(40) + i })
  s += e1.message.length + e2.message.length
}
const m = 500
const errs: Error[] = []
const fill: any[] = []
for (let i = 0; i < m; i++) {
  errs.push(new Error("m", { cause: "s" + (i % 10) }))
  errs.push(new Error("m", { cause: "h".repeat(40) + i }))
  fill.push("f".repeat(40) + i)
}
let ls = 0
let tail = ""
for (let r = 0; r < 3; r++) {
  for (let i = 0; i < m; i++) {
    const a: any = errs[2 * i].cause
    const b: any = errs[2 * i + 1].cause
    ls += a.length + b.length
    tail = a + b.slice(38)
    fill.push("g".repeat(40) + i)
  }
}
console.log(s, ls, tail, fill.length)
