// An `any` argument into a `number` / `boolean` / `string` parameter of
// a constructor or a method binds the value as passed (§10.2.1.3), as
// does one into a parameter property.

class C {
  x: number
  constructor(x: number) {
    this.x = x
  }
  m(y: number): string {
    return typeof y + ":" + (y + 1)
  }
  b(f: boolean): string {
    return typeof f + ":" + f
  }
  st(v: string): string {
    return typeof v + ":" + v
  }
}
const s: any = "5"
const nul: any = null
const four: any = 4
const c = new C(s)
console.log(typeof c.x, c.x + 1)
console.log(c.m(s), c.m(nul), c.b(s), c.b(nul), c.st(four), c.st(nul))
console.log(c.m(four), new C(four).x + 1, new C(3).m(2))

class P {
  constructor(public k: number) {}
}
console.log(new P(s).k + 1, new P(four).k + 1, new P(1).k + 1)

// a literal default still takes a run-time `undefined`, and only that
class D {
  x: number
  constructor(x: number = 3) {
    this.x = x
  }
  dm(y: number = 7): string {
    return typeof y + ":" + y
  }
}
const u: any = undefined
console.log(typeof new D(s).x, new D(s).x, new D(u).x, new D(nul).x, new D().x)
const d = new D(1)
console.log(d.dm(s), d.dm(u), d.dm(nul), d.dm())

class Sub extends D {
  constructor(v: number) {
    super(v)
  }
}
const t: any = true
console.log(typeof new Sub(s).x, new Sub(t).x)
