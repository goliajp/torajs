// A `number` static field, or a top-level `number` binding, that a
// later store hands an `any` value holds that value as it is
// (§13.15.2 converts nothing), and a function declared to return
// `number` hands it back as it is too (§10.2.1.12). The read from the
// function body converted it to a number: `string 121` came out as
// `number 13`.
class S {
  static n: number = 1
  static k: number = 5
  static get(): number {
    return S.n
  }
  static twice(): number {
    return S.k * 2
  }
}
const h: any = "12"
S.n = h
const v = S.get()
console.log(typeof v, v + 1, typeof S.n, S.twice())

let x: number = 1
function gx(): number {
  return x
}
x = h
console.log(typeof gx(), gx() + 1)

let y: number = 2
function gy(): number {
  return y
}
function sety(v: any) {
  y = v
}
console.log(gy() + 1)
sety("7")
console.log(typeof gy(), gy() + 1)

// a binding no store hands an any value keeps its number
let z: number = 3
function gz(): number {
  return z
}
z = z + 1
console.log(typeof gz(), gz() + 1)
