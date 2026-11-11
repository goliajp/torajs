// A method name two unrelated classes declare, called through a receiver
// typed by one class that holds an instance of the other (a class
// admitted into an array of the first), with `any` arguments: each
// instance runs its own body, which binds the value as passed
// (§10.2.1.3) and takes its own default for an `undefined` (§10.2.11).

class P {
  m(a: number = 2, b: number = 5) {
    return a + b
  }
  n(a: number, b: string) {
    return typeof a + ":" + typeof b
  }
  k(a: number = 1, b: number = 7) {
    return a + b
  }
}
class Q {
  m(a: number = 2, b: number = 5) {
    return a * b
  }
  n(a: number, b: string) {
    return "Q" + typeof a + typeof b
  }
  k(a: number = 10, b: number = 20) {
    return a * b
  }
}
const ps: P[] = [new P(), new Q()]
const u: any = 3
const w: any = undefined
const s: any = "4"
const z: any = null
for (const p of ps) {
  console.log(p.m(u), p.m(w), p.m(s), p.m(z, w), p.m(), p.m(u, s))
  console.log(p.n(s, u), p.n(u, s), p.n(w, z))
  console.log(p.k(u), p.k(w), p.k(s), p.k(u, w), p.k(), p.k(undefined, u))
}
