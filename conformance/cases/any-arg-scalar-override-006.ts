// An `any` argument into an overridden method whose receiver holds an
// instance of an unrelated class that came in through an `any`.

class R {
  m(x: number) {
    return "R" + typeof x
  }
}
class S extends R {
  m(x: number) {
    return "S" + typeof x
  }
}
class T {
  m(x: number) {
    return "T" + typeof x
  }
}
const t: any = new T()
const a: any = "3"
const b: any = 4
for (const r of [new S(), t, new R()] as R[]) console.log(r.m(a), r.m(b))
const one: R = t
console.log(one.m(a), one.m(b))
