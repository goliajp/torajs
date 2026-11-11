// An `any` argument into an overridden method whose receiver holds an
// instance of a class a mixin function returns.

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
function tagged(Base: typeof R) {
  return class extends Base {
    m(x: number) {
      return "M" + typeof x
    }
  }
}
const M = tagged(R)
const a: any = "3"
const b: any = 4
const rs: R[] = [new R(), new S(), new M()]
for (const r of rs) console.log(r.m(a), r.m(b))
