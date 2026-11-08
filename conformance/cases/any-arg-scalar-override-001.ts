// An `any` argument into a scalar parameter of a method overridden
// below the receiver's static class binds as passed (§10.2.1.3) in
// whichever body the instance runs: number, string, boolean and bigint
// parameters, several levels, an abstract base, a call through `this`.

class R {
  m(x: number): string {
    return "R" + typeof x
  }
}
class S extends R {
  m(x: number): string {
    return "S" + typeof x
  }
}
const a: any = "3"
const r: R = new S()
console.log(r.m(a))
console.log(r.m(3))
const b: any = 4
console.log(r.m(b))
const r2: R = new R()
console.log(r2.m(a))

class T {
  ts(x: string): string {
    return "T" + typeof x + x
  }
  tb(x: boolean): string {
    return "T" + typeof x
  }
  tg(x: bigint): string {
    return "T" + typeof x
  }
}
class U extends T {
  ts(x: string): string {
    return "U" + typeof x
  }
  tb(x: boolean): string {
    return "U" + typeof x
  }
  tg(x: bigint): string {
    return "U" + typeof x
  }
}
const t: T = new U()
const n: any = 5
console.log(t.ts(n), t.tb(n), t.tg(n))
const s: any = "s"
console.log(t.ts(s))
const bo: any = true
console.log(t.tb(bo))
const bi: any = 7n
console.log(t.tg(bi))

abstract class A {
  abstract m(x: number): string
  call(v: any): string {
    return this.m(v)
  }
}
class B extends A {
  m(x: number): string {
    return "B" + typeof x
  }
}
class C extends B {
  m(x: number): string {
    return "C" + typeof x
  }
}
class D extends C {}
const z: any = "z"
const xs: A[] = [new B(), new C(), new D()]
for (const o of xs) console.log(o.m(z), o.call(z))
const bb: B = new D()
console.log(bb.m(z))
const cc: C = new D()
console.log(cc.m(z))
const nu: any = null
console.log(bb.m(nu))
const un: any = undefined
console.log(bb.m(un))
