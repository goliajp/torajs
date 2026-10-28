// An optional call through a nullable binding of a plain function type
// whose result lives on the heap or is a boolean: the hit path boxes
// the returned value whatever its repr, and a nullish callee answers
// undefined.
type A = (n: number) => number[]
type O = (x: number) => { v: number; s: string }
type B = (x: number) => boolean
function range(n: number): number[] {
  const out: number[] = []
  for (let i = 0; i < n; i++) out.push(i * 0.5)
  return out
}
function wrap(x: number): { v: number; s: string } {
  return { v: x, s: 'w' + x }
}
function pos(x: number): boolean {
  return x > 0
}
function arr(g: A | null, n: number): any {
  return g?.(n)
}
function obj(g: O | undefined, x: number): any {
  return g?.(x)
}
function flag(g: B | null, x: number): any {
  return g?.(x)
}
const a = arr(range, 3)
console.log(a, a.length, arr(null, 3))
const o = obj(wrap, 2.5)
console.log(o.v, o.s, obj(undefined, 1))
console.log(flag(pos, 1), flag(pos, -1), flag(null, 1), typeof flag(pos, 0))
