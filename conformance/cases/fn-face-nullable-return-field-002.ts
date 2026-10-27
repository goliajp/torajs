// A nullable function value of one face handed to a nullable slot of
// another through a return, a class field store, a constructor store,
// an object literal's field and a struct field store keeps its own face
// when called, whether the slot admits `undefined` or `null`.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
const fn: F | null = (x) => x * 3

function getN(): G | null {
  return fn
}
const n = getN()
console.log(n === null, n!(2))

class C {
  g: G | undefined
  h: G | null = null
  constructor(v: F | undefined) {
    this.g = v
  }
}
const c = new C(fu)
console.log(c.g!(5))
c.h = fn
console.log(c.h!(5))
c.h = null
console.log(c.h === null)

const o: { g: G | undefined } = { g: fu }
console.log(o.g!(7))
const p: { g: G | null } = { g: null }
p.g = fn
console.log(p.g!(7))

let u: F | undefined = undefined
const q = new C(u)
console.log(q.g === undefined, typeof q.g)
u = fu
q.g = u
console.log(q.g!(9))
