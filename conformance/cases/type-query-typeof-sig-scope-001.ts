const x: string = "s"
function g(x: number, y: typeof x): number {
  return x + y
}
const h: typeof g = (a, b) => a + b
console.log(h(1, 2))
function n(s: string): string {
  return s + "?"
}
function f(cb: typeof n): string {
  function n(k: number): number {
    return k * 2
  }
  return String(cb(4)) + n(1)
}
const f2: typeof f = f
console.log(f2((k) => k + 1))
const r: string = "t"
function p(): typeof r {
  const r = 1.5
  return r
}
const p2: typeof p = p
console.log(p2() + 1)
const q = (z: number, w: typeof z): typeof z => z * w
const q2: typeof q = q
console.log(q2(3, 4) + 1)
