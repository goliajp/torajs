// An `any` argument into a scalar parameter of a method whose name more
// than one class declares binds the value as passed (§10.2.1.3), as it
// does for a method only one class declares: the call resolves the body
// by the receiver's class and no conversion runs on the way in.

class P {
  m(x: number) {
    return typeof x
  }
  b(x: boolean) {
    return typeof x + String(x)
  }
  g(x: bigint) {
    return typeof x
  }
  s(x: string) {
    return typeof x
  }
  id(x: number) {
    return x
  }
  static sm(x: number) {
    return typeof x
  }
}
class Q {
  m(x: number) {
    return "Q" + typeof x
  }
  b(x: boolean) {
    return "Q" + typeof x
  }
  g(x: bigint) {
    return "Q" + typeof x
  }
  s(x: string) {
    return "Q" + typeof x
  }
  id(x: number) {
    return x
  }
  static sm(x: number) {
    return "Q" + typeof x
  }
}
const a: any = "3"
const n: any = 7
const u: any = undefined
const t: any = true
const p = new P()
const q = new Q()
console.log(p.m(a), q.m(a), p.m(n), q.m(u), p.b(a), q.b(t), p.g(a), q.g(5n as any), p.s(n), q.s(a))
console.log(P.sm(a), Q.sm(a), typeof p.id(a), p.id(a), p.id(n) + 1, q.id(u))

// an instance in `any` alongside
class D {
  m(x: string) {
    return "D" + typeof x
  }
}
const z: any = new D()
console.log(p.m(a), z.m(4), (p as any).m(a))

// an override above the receiver's class only: the call resolves to one body
class R {
  m(x: number) {
    return "R" + typeof x
  }
  k(x: string) {
    return "R" + typeof x
  }
}
class S extends R {
  m(x: number) {
    return "S" + typeof x
  }
}
class T extends S {}
const s2: S = new T()
console.log(s2.m(a), new T().m(n), new S().m(u), s2.k(n), new R().k(a))

// the typed kind still runs the typed body
let acc = 0
const vals: any[] = [1, 2, 3, 4]
for (let i = 0; i < 1000; i++) acc += p.id(vals[i % 4]) + q.id(vals[(i + 1) % 4])
console.log(acc)
