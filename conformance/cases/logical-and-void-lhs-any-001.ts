// `a && b` with a statically falsy lhs answers the lhs (§13.13). When
// the rhs is `any` the whole expression is `any`, and the lhs value
// must keep its own identity there: a void call's result is
// `undefined`, a null-returning call's is `null`.
let k = 0
function tick(n: number): void {
  k += n
}
function nul(): null {
  return null
}
function a3(n: number): any {
  if (n === 0) return 1.5
  const r = tick(n) && a3(n - 1)
  return r
}
function a4(n: number): any {
  if (n === 0) return 2.5
  return tick(n) && a4(n - 1)
}
function a5(n: number): any {
  if (n === 0) return 0.5
  return nul() && a5(n - 1)
}
const vals: any[] = [a3(2), a4(2), a5(2)]
console.log(vals[0], vals[1], vals[2], k)
console.log(typeof vals[0], typeof vals[1], typeof vals[2])
console.log(JSON.stringify(vals), vals[0] === undefined, vals[2] === null)
const anyv: any = 3.25
const w1 = tick(0.5) && anyv
const w2 = nul() && anyv
console.log(w1, w2, w1 === undefined, w2 === null, k)
// the rhs never runs
let ran = 0
function side(): any {
  ran += 1
  return 7.75
}
const w3 = tick(1) && side()
console.log(w3, ran)
// `||` evaluates the rhs
const w4 = tick(1) || side()
console.log(w4, ran)
// typed rhs: the lhs still answers `&&`, the rhs answers `||`
const t1 = tick(0.25) && 1.5
const t2 = nul() && 'never'
const t3 = tick(0.25) || 2.5
const t4 = nul() || 'rhs'
console.log(t1, t2, t3, t4, typeof t1, typeof t2, k)
// `||` with a null lhs and an any rhs
const w5 = nul() || side()
console.log(w5, ran)
// an any-typed `&&` whose lhs is an undefined / null literal
const u1: any = undefined && anyv
const u2: any = null && anyv
console.log(u1, u2, u1 === undefined, u2 === null)
