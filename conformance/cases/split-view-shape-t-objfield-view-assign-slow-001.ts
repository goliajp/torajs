// a view written into a member of a literal holding a view, read after the freed blocks are reused
const argc = process.argv.length > 0 ? 1 : 2
const line = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(",")
const lines = ["a", "b".repeat(argc * 3), "c".repeat(argc * 20), "dd"].join(", ")
function churn(): number { const j: string[] = []; for (let i = 0; i < 64; i++) j.push("Z".repeat(argc * 31)); return j.length }
function clobber(d: number): number { const a = [d, d + 1, d + 2, d + 3, d + 4, d + 5, d + 6, d + 7]; let s = 0; for (let i = 0; i < a.length; i++) s = s + a[i]; return d > 0 ? clobber(d - 1) + s : s }
function f(s: string): string {
  const seed = "q,r".split(",")
  const o = { k: seed[0] }
  for (const p of s.split(", ")) { o.k = p; if (p.length === 3) break }
  churn(); clobber(30)
  return o.k + "/" + o.k.length
}
console.log(f(lines), f(lines + ""))