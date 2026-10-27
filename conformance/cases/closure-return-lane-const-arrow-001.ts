// A mixed-literal return written as a const arrow: the lifted arrow is
// never read by its own name, so where its value lands is read through
// the const. Here the plain one lands in an annotated binding and a
// parameter, each calling it on its own lane; a const arrow read only
// by calls applied all the way down may still answer together.
type F = (x: number) => number
const f: F = (x) => x + 1
function inc(x: number): number {
  return x + 10
}
const mixA = (b: boolean): (() => F) => {
  if (b) return () => f
  return () => inc
}
const h: F = mixA(false)()
console.log(h(1))
function use(p: F): number {
  return p(2)
}
console.log(use(mixA(false)()))
const mixB = (b: boolean): (() => F) => {
  if (b) return () => f
  return () => inc
}
console.log(mixB(true)()(3), mixB(false)()(3))
