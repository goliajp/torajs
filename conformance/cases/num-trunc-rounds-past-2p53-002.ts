// More products past 2^53 under a truncation: a Math.imul argument,
// two int32 variables multiplied, a negative constant multiplier, a
// subtraction after the product, a loop counter times a large
// constant, and an array element times a constant.
const n = parseInt(process.argv[2] ?? '200000', 10)

// one loop per shape, so each product has the truncation as its only
// reader
let s1 = 1
let imulAcc = 0
for (let i = 0; i < n; i = i + 1) {
  s1 = (s1 * 69069 + 1) & 0x7fffffff
  imulAcc = (imulAcc ^ Math.imul(s1 * 1103515245 + 12345, 3)) | 0
}
let s2 = 1
let negAcc = 0
for (let i = 0; i < n; i = i + 1) {
  s2 = (s2 * 69069 + 1) & 0x7fffffff
  negAcc = (negAcc ^ ((s2 * -1103515245) | 0)) | 0
}
let s3 = 1
for (let i = 0; i < n; i = i + 1) {
  s3 = (s3 * 1103515245 - 12345) & 0x7fffffff
}
console.log(imulAcc, negAcc, s3)

let a = 1
let b = 7
let vv = 0
let sq = 0
for (let i = 0; i < n; i = i + 1) {
  a = (a * 69069 + 1) | 0
  b = (b * 1664525 + 1013904223) | 0
  vv = (vv ^ ((a * b) | 0)) | 0
  sq = (sq ^ ((a * a) | 0)) | 0
}
console.log(a, b, vv, sq)

let ctr = 0
for (let i = 2097000; i < 2099000; i = i + 1) {
  ctr = (ctr ^ ((i * 4294967291) | 0)) | 0
}
console.log(ctr)

const xs: number[] = []
let e = 1
for (let i = 0; i < 1024; i = i + 1) {
  e = (e * 69069 + 1) & 0x7fffffff
  xs.push(e)
}
let elAcc = 0
for (let i = 0; i < n; i = i + 1) {
  elAcc = (elAcc ^ ((xs[i & 1023] * 1103515245) | 0)) | 0
}
console.log(elAcc)
