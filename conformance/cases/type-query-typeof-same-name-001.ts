function f() {
  type v = number
  let v = "s"
  const t: typeof v = v + "!"
  const n: v = 41
  return t + (n + 1)
}
console.log(f())
type Pt = { x: number }
function g() {
  type Pt = string
  const Pt = { x: 3, y: 4 }
  const q: typeof Pt = { x: 1, y: 2 }
  const s: Pt = "p"
  return s + (q.x + q.y + Pt.y)
}
console.log(g())
