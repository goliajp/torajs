// An `any` argument into an overridden method whose receiver, typed as
// the base class, holds an instance of an unrelated class that came in
// through an `any`: that class's method binds the argument as passed.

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
const t: any = new T(),
  a: any = "3",
  b: any = 4
for (const r of [new S(), t] as R[]) console.log(r.m(a), r.m(b))
