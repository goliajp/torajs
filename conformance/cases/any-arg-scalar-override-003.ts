// An `any` argument into an overridden method whose receiver was built
// by a constructor that took an `any` argument too: the instance is the
// class's own and runs its own override.

class R {
  m(x: number) {
    return "R" + typeof x
  }
}
class S extends R {
  constructor(public k: number) {
    super()
  }
  m(x: number) {
    return "S" + typeof x + this.k
  }
}
class U extends S {
  m(x: number) {
    return "U" + typeof x + this.k
  }
}
const k: any = 1
const a: any = "3"
const b: any = 4
const r: R = new S(k)
console.log(r.m(a), r.m(b))
const rs: R[] = [new R(), new S(k), new U(k), new S(2), new U(b)]
for (const o of rs) console.log(o.m(a), o.m(b), o instanceof S, o instanceof U)
const s: S = new U(k)
console.log(s.m(a), s.m(b), s.k)
