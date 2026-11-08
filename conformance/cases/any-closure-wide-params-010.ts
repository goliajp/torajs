// A nine-parameter function stored in a `=> void` binding returns a
// value; a call that reads the result sees it.

type V9 = (a: number, b: number, c: number, d: number, e: number, f: number, g: number, h: number, i: number) => void
const h: V9 = (a, b, c, d, e, f, g, hh, i) => a + i
const r = h(1, 2, 3, 4, 5, 6, 7, 8, 9)
console.log(r)
function run(cb: V9) {
  return cb(10, 0, 0, 0, 0, 0, 0, 0, 5)
}
console.log(run((a, b, c, d, e, f, g, hh, i) => a * i))
console.log(run(() => undefined))
