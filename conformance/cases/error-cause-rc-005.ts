// options is a Proxy whose get trap returns a fresh object for cause: a loop that drops every Error, then Errors kept and read
const n = process.argv.length > 2 ? Number(process.argv[2]) : 1000
function mk(i: number): any {
  return { k: i, s: "x".repeat(40) + i }
}
let gets = 0
function opts(i: number): any {
  return new Proxy(
    { cause: 0 },
    {
      get(t: any, key: any, r: any) {
        if (key === "cause") {
          gets++
          return mk(i)
        }
        return t[key]
      },
    },
  )
}
let s = 0
for (let i = 0; i < n; i++) {
  const e = new Error("m", opts(i))
  s += e.message.length
}
const m = 500
const errs: Error[] = []
const fill: any[] = []
for (let i = 0; i < m; i++) {
  errs.push(new Error("m", opts(i)))
  fill.push(mk(-i))
}
let ks = 0
let ls = 0
for (let r = 0; r < 3; r++) {
  for (let i = 0; i < m; i++) {
    const c: any = errs[i].cause
    ks += c.k
    ls += c.s.length
    fill.push(mk(i + r))
  }
}
const last: any = errs[m - 1].cause
console.log(s, gets, ks, ls, fill.length)
console.log(last.k, last.s)
