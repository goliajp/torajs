// a bare function a call hands back joins a slot that holds fn
// objects (`o ?? g(c)`, `o || g(c)`): it joins as that function's one
// object, and the join's release balances across many evaluations
type F = (x: number) => number
type G = (c: boolean) => F
function inc(x: number): number { return x + 1 }
function dbl(x: number): number { return x * 2 }
// written through the plain spelling before any object of inc exists
inc.tag = "i"
function pick(c: boolean): F { return c ? inc : dbl }
function join(o: F | undefined, g: G, c: boolean): number {
  const h = o ?? g(c)
  return h(10)
}
function either(o: F | null, g: G, c: boolean): number {
  const h = o || g(c)
  return h(10)
}
function same(o: F | undefined, g: G, c: boolean): string {
  const h = o ?? g(c)
  return `${h === inc} ${h === dbl} ${(h as any).tag}`
}
console.log(same(undefined, pick, true), same(undefined, pick, false), same((x) => x, pick, true))
console.log(join((x) => x * 3, pick, true), join(undefined, pick, true), join(undefined, pick, false))
console.log(either((x) => x - 3, pick, true), either(null, pick, false))
let s = 0
for (let i = 0; i < 100000; i++) {
  s += join(undefined, pick, (i & 1) === 0) + either(null, pick, (i & 2) === 0)
  if ((i & 1023) === 0) s += join((x) => x, pick, true)
}
console.log(s, (inc as any).tag)
