// splice and fill with a spread among their arguments (§13.3.8.1
// ArgumentListEvaluation): which position each value lands in is not
// written out, so a value stored may come from any of them, into an
// array of `undefined` alone and into an integer `number[]` alike.

const at = [1, 0]
const f = [undefined]
f.splice(...at, "s")
console.log(f.length, typeof f[1], f[1] + "!")

const g = [undefined, undefined]
Array.prototype.splice.call(g, ...at, 7)
console.log(g.length, typeof g[1], g[1] + 1)

const n = [1, 2, 3]
const fr = [0.5, 1, 2]
n.fill(...fr)
console.log(n[0], n[1], n[2], n[1] + n[2])

const m = [4, 5, 6]
const sp = [1, 1, 2.5]
m.splice(...sp)
console.log(m.length, m[0], m[1], m[2] * 2)
