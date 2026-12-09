// cause held outside the Error: the Error is dropped, same-size values are allocated, then the cause is read
const n = process.argv.length > 2 ? Number(process.argv[2]) : 2000
function mkErr(c: any): number {
  const e = new Error("m", { cause: c })
  return e.message.length
}
const objs: any[] = []
const arrs: any[] = []
const strs: string[] = []
let s = 0
let mid = 0
for (let i = 0; i < n; i++) {
  const o: any = { k: i, s: "obj-" + "x".repeat(40) + i }
  const a: any = [i, i + 1, i + 2]
  const t: string = "str-" + "y".repeat(40) + i
  s += mkErr(o) + mkErr(a) + mkErr(t)
  const f1: any = { k: -i, s: "fil-" + "z".repeat(40) + i }
  const f2: any = [-i, -i - 1, -i - 2]
  const f3: string = "fil-" + "w".repeat(40) + i
  mid += o.k + o.s.length + a[1] + t.length + f1.k + f2[0] + f3.length
  objs.push(o)
  arrs.push(a)
  strs.push(t)
}
const fill: any[] = []
for (let i = 0; i < n; i++) {
  fill.push({ k: -i, s: "fil-" + "z".repeat(40) + i })
  fill.push([-i, -i - 1, -i - 2])
  fill.push("fil-" + "w".repeat(40) + i)
}
let ks = 0
let ls = 0
let asum = 0
for (let i = 0; i < n; i++) {
  ks += objs[i].k
  ls += objs[i].s.length + strs[i].length
  asum += arrs[i][0] + arrs[i][2]
}
console.log(s, mid, ks, ls, asum, fill.length)
console.log(objs[n - 1].s, strs[n - 1], arrs[n - 1].join(","))
