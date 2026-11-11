// An `any` argument into a method no class below the receiver's
// overrides, while the receiver, typed as that class, holds an instance
// of an unrelated class that came in through an `any`: that class's
// method binds the argument as passed.

class R {
  m(x: number) {
    return "R" + typeof x
  }
}
class S extends R {}
class T {
  m(x: number) {
    return "T" + typeof x
  }
}
const t: any = new T(),
  a: any = "3",
  b: any = 4
const r: R = t
console.log(r.m(a), r.m(b))
for (const o of [new R(), new S(), t] as R[]) console.log(o.m(a), o.m(b))
