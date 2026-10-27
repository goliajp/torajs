// A method returning a nullable function of another face: its call's
// result keeps that face, called at once or through a binding, and an
// override's return counts for a call through the base class.
type F = (x: number) => number
type G = (x: number) => unknown
const fu: F | undefined = (x) => x + 1
class K {
  get(): G | undefined {
    return fu
  }
}
const k = new K()
console.log(k.get()!(1))
const r = k.get()
console.log(r!(2))
class B {
  get(): G | undefined {
    return undefined
  }
}
class D extends B {
  get(): G | undefined {
    return fu
  }
}
const b: B = new D()
console.log(b.get()!(3))
