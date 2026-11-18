// Loop-invariant operands of a concat whose length alone is read, set
// once before each loop: null (it reads as "null"), empty, long, a
// view, a loop that never runs, and both sides variables.
const far = process.argv.length > 99
const n = far ? 0 : 40
const t0 = far ? 'z' : null
const t1 = far ? 'z' : ''
const t2 = far ? 'z' : 'xyz'
const t3 = far ? 'z' : 'a much longer tail than the prefix'
let a = 0
for (let i = 0; i < n; i = i + 1) {
  a = a + ('pre' + t0).length
}
let b = 0
for (let i = 0; i < n; i = i + 1) {
  b = b + ('pre' + t1).length
}
let c = 0
for (let i = 0; i < n; i = i + 1) {
  c = c + (t2 + 'post').length
}
let d = 0
for (let i = 0; i < n; i = i + 1) {
  d = d + (t3 + t0).length
}
let never = 0
for (let i = 0; i < n - 100; i = i + 1) {
  never = never + (t0 + 'x').length
}
const view = t3.slice(2, 9)
let e = 0
for (let i = 0; i < n; i = i + 1) {
  e = e + (view + t2).length
}
console.log(a, b, c, d, never, e)
