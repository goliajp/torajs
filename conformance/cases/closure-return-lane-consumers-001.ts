// The value a mixed-literal return hands back lands in slots carrying
// their own annotation (a const, a parameter, a field, an element, a
// let, another return, a callback): each still calls it on its lane.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}
function mix(b: boolean): () => F {
  if (b) return () => f
  return () => inc
}
const g: () => F = mix(false)
console.log(g()(1))
function use(p: () => F): number {
  return p()(1)
}
console.log(use(mix(false)))
const o: { h: () => F } = { h: mix(false) }
console.log(o.h()(1))
const arr: (() => F)[] = [mix(false)]
console.log(arr[0]()(1))
const h: F = mix(false)()
console.log(h(1), [1, 2].map(mix(false)()).join(","))
function relay(): () => F {
  return mix(false)
}
console.log(relay()()(1))
let gl: () => F = mix(false)
gl = mix(false)
console.log(gl()(1))
const u = mix(false)
console.log(u()(1))
