// A product or sum that may pass 2^53 rounds to a double before a
// bitwise operator truncates it: the linear congruential step, the
// FNV step, and the same product under every truncating operator.
const n = parseInt(process.argv[2] ?? '200000', 10)

let seed = 1
for (let i = 0; i < 6; i = i + 1) {
  seed = (seed * 1103515245 + 12345) & 0x7fffffff
  console.log(seed)
}

let lcg = 1
let lcgAcc = 0
for (let i = 0; i < n; i = i + 1) {
  lcg = (lcg * 1103515245 + 12345) & 0x7fffffff
  lcgAcc = (lcgAcc + lcg) % 1000000007
}
console.log(lcg, lcgAcc)

let h = 2166136261
for (let i = 0; i < n; i = i + 1) {
  h = ((h ^ (i & 255)) * 16777619) >>> 0
}
console.log(h)

// one loop per operator, so each product has the truncation as its
// only reader
let a1 = 1
let andAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a1 = (a1 * 69069 + 1) | 0
  andAcc = (andAcc + ((a1 * 1103515245) & 0xffff)) | 0
}
let a2 = 1
let orAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a2 = (a2 * 69069 + 1) | 0
  orAcc = (orAcc ^ ((a2 * 1103515245 + 12345) | 0)) | 0
}
let a3 = 1
let xorAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a3 = (a3 * 69069 + 1) | 0
  xorAcc = xorAcc ^ (a3 * 1103515245 + 12345)
}
let a4 = 1
let shlAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a4 = (a4 * 69069 + 1) | 0
  shlAcc = (shlAcc ^ ((a4 * 1103515245) << 3)) | 0
}
let a5 = 1
let shrAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a5 = (a5 * 69069 + 1) | 0
  shrAcc = (shrAcc ^ ((a5 * 1103515245) >> 7)) | 0
}
let a6 = 1
let ushrAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a6 = (a6 * 69069 + 1) | 0
  ushrAcc = (ushrAcc ^ ((a6 * 1103515245) >>> 9)) | 0
}
let a7 = 1
let notAcc = 0
for (let i = 0; i < n; i = i + 1) {
  a7 = (a7 * 69069 + 1) | 0
  notAcc = (notAcc ^ ~(a7 * 1103515245 + 12345)) | 0
}
console.log(andAcc, orAcc, xorAcc, shlAcc, shrAcc, ushrAcc, notAcc)

function step(s: number): number {
  return (s * 1103515245 + 12345) & 0x7fffffff
}
class Rng {
  s: number
  constructor(s: number) {
    this.s = s
  }
  next(): number {
    this.s = (this.s * 1103515245 + 12345) & 0x7fffffff
    return this.s
  }
}
let fs = 1
const r = new Rng(1)
let clsAcc = 0
for (let i = 0; i < n; i = i + 1) {
  fs = step(fs)
  clsAcc = (clsAcc ^ r.next()) | 0
}
console.log(fs, r.s, clsAcc)
