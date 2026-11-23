// Truncations whose operand passes 2^53 by other routes: a modular
// product, three integers near 2^53 added, a negation, a remainder of
// a value near 2^40, a product taken mod 8 as an index, and an index
// past every array length.
const n = parseInt(process.argv[2] ?? '200000', 10)

let a = 123456789
let b = 987654321
let plain = 0
for (let i = 0; i < n; i = i + 1) {
  a = ((a * 48271) % 2147483647) | 0
  b = ((b * 16807) % 2147483647) | 0
  plain = (plain + ((a * b) % 1000000007)) % 1000000007
}
let c = 123456789
let d = 987654321
let sunk = 0
for (let i = 0; i < n; i = i + 1) {
  c = ((c * 48271) % 2147483647) | 0
  d = ((d * 16807) % 2147483647) | 0
  sunk = (sunk ^ (((c * d) % 1000000007) | 0)) | 0
}
console.log(a, b, plain, c, d, sunk)

const big = process.argv.length > 0
const p = big ? 9007199254740991 : 1
const q = big ? 9007199254740990 : 2
const r = big ? 9007199254740989 : 3
console.log((p + q) | 0, (p + q) & 0xffff, (p + q + r) | 0, (p + q - r + p) >>> 0)
console.log(p + q, p + q + r)

let x = 1
let negAcc = 0
let remAcc = 0
for (let i = 0; i < n; i = i + 1) {
  x = (x * 69069 + 1) & 0x7fffffff
  const w = x * 1024 + (i & 1023)
  negAcc = (negAcc ^ (-w | 0)) | 0
  remAcc = (remAcc ^ ((w % 1000003) | 0)) | 0
}
console.log(x, negAcc, remAcc)

const tbl: number[] = [1, 2, 3, 4, 5, 6, 7, 8]
let t = 1
let idxAcc = 0
for (let i = 0; i < n; i = i + 1) {
  t = (t * 69069 + 1) & 0x7fffffff
  idxAcc = idxAcc + tbl[(t * 1103515245 + 12345) % 8]
}
console.log(t, idxAcc)

const arr: number[] = [10, 20, 30]
let u = 3
let missing = 0
for (let i = 0; i < 1000; i = i + 1) {
  u = (u * 69069 + 1) & 0x7fffffff
  const v = arr[u * u * u]
  if (v === undefined) missing = missing + 1
}
console.log(u, missing, arr[u * 0], arr[(u & 1) * 2])
