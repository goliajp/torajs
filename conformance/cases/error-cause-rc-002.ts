// the Error is the only holder of its cause: read e.cause contents several times with same-size allocations between
const n = process.argv.length > 2 ? Number(process.argv[2]) : 2000
const errs: Error[] = []
const fill: any[] = []
for (let i = 0; i < n; i++) {
  errs.push(new Error("m", { cause: { k: i, s: "x".repeat(40) + i } }))
  errs.push(new Error("m", { cause: [i, i + 1, i + 2] }))
  errs.push(new Error("m", { cause: "y".repeat(40) + i }))
  fill.push({ k: -i, s: "z".repeat(40) + i })
}
let ks = 0
let ls = 0
let asum = 0
for (let r = 0; r < 3; r++) {
  for (let i = 0; i < n; i++) {
    const c0: any = errs[3 * i].cause
    const c1: any = errs[3 * i + 1].cause
    const c2: any = errs[3 * i + 2].cause
    ks += c0.k
    ls += c0.s.length + c2.length
    asum += c1[0] + c1[2]
    fill.push({ k: i, s: "q".repeat(40) + i })
    fill.push([-i, -i - 1, -i - 2])
    fill.push("w".repeat(40) + i)
  }
}
const last: any = errs[3 * (n - 1)].cause
const lastA: any = errs[3 * (n - 1) + 1].cause
const lastS: any = errs[3 * (n - 1) + 2].cause
console.log(ks, ls, asum, fill.length)
console.log(last.k, last.s, lastA.join(","), lastS)
