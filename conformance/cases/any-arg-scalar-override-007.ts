// An `any` argument into an overridden method whose receiver was built
// by a constructor that took an `any` argument and may answer another
// object (§10.2.2 step 13): an instance the constructor keeps is the
// class's own and runs its own override; an object it answers instead
// runs that object's method.

class R {
  m(x: number) {
    return "R" + typeof x
  }
}
class S extends R {
  k: number
  constructor(k: number) {
    super()
    this.k = k
    if (k < 0) return new R() as S
  }
  m(x: number) {
    return "S" + typeof x + this.k
  }
}
const k: any = 1
const a: any = "3"
const r: R = new S(k)
console.log(r.m(a), r.m(3))
const rs: R[] = [new R(), new S(k), new S(2)]
for (const o of rs) console.log(o.m(a), o instanceof S)
const neg: any = -1
const o2: R = new S(neg)
console.log(o2.m(a), o2 instanceof S)
