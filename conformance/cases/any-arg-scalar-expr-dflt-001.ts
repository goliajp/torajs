// An `any` argument that is `undefined` at run time takes the parameter's
// default even when the default is an expression or a bigint literal
// (§10.2.11: the initializer is evaluated for an undefined argument, in
// parameter order, in the callee); any other value binds as passed
// (§10.2.1.3), `null` included.

function f(x: number = Math.floor(2.5)) {
  return x
}
const g = (x: number = Math.floor(2.5)) => x
function s(x: string = String(1) + "z") {
  return x
}
function bi(x: bigint = BigInt(2)) {
  return x
}
function bl(x: bigint = 2n) {
  return x
}
function nl(x: number = 4) {
  return x
}
function two(a: number, b: number = a + 1) {
  return b
}
class K {
  v: number
  constructor(x: number = Math.floor(3.5)) {
    this.v = x
  }
  m(x: number = Math.floor(2.5)) {
    return x
  }
  mb(x: bigint = 2n) {
    return x
  }
  static sm(x: string = String(5)) {
    return x
  }
}
const u: any = undefined
console.log(f(u), g(u), s(u), bi(u), bl(u), nl(u), two(1, u))
console.log(f(), g(), s(), bi(), bl(), nl(), two(1))
console.log(f(undefined), s(undefined), bl(undefined))
const k = new K(u)
console.log(k.v, k.m(u), k.mb(u), K.sm(u), new K().v, k.m(), K.sm())
const fa: any = f
const ka: any = k
console.log(fa(u), ka.m(u), ka.mb(u), fa(), ka.m())
const v: any = 9
console.log(f(v), s(v), k.m(v), two(1, v))

function nul(x: number | undefined = Math.floor(2.5)) {
  return x
}
console.log(nul(u), nul(undefined))
let mu: number | undefined = undefined
console.log(f(mu as any))
