class C { constructor(public x: number) {} m() { return this.x + 1 } }
const i: InstanceType<typeof C> = new C(2)
console.log(i.m(), i instanceof C)
let v = 5
const w: typeof v = 6.5
console.log(w.toFixed(2))
function outer(v: string) {
  const s: typeof v = v + "!"
  return s.toUpperCase()
}
console.log(outer("hi"))
function inner() {
  const v = "shadow"
  let t: typeof v = "x"
  t = t + v
  return t.length
}
console.log(inner())
const o = { a: 1, b: "s" }
type O = typeof o
const q: O = { a: 3, b: "u" }
console.log(q.a + 1, q.b)
const r = { a: 4, b: "w" } as typeof o
console.log(r.a, r.b)
function mk() { return { n: 1, s: "k" } }
const m1: typeof mk = () => ({ n: 2, s: "j" })
console.log(m1().n, m1().s)
const nv: typeof v | null = null
console.log(nv)
const arr = [1, 2, 3]
const a2: typeof arr = [4, 5]
console.log(a2.length, a2[1] + 1)
for (const e of arr) {
  const f: typeof e = e * 10
  console.log(f)
}
try { throw new Error("z") } catch (err) { const g: typeof err = err; console.log((g as Error).message) }
function useCb(cb: typeof outer): string { return cb("x") }
console.log(useCb(outer))
const fa = (n: number): number => n * 3
const fb: typeof fa = (k) => k - 1
console.log(fb(10))
const ma = new Map<string, number>()
const mb: typeof ma = new Map()
mb.set("a", 1)
console.log(mb.get("a"))
const shadowO = 1
function local() { const shadowO = "s"; type T = typeof shadowO; const t: T = shadowO + "!"; return t.length + shadowO.length }
console.log(local(), shadowO)
