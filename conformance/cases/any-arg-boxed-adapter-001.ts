// A class method called through an `any` receiver with an argument of
// another kind than its scalar parameter binds it as passed, whether
// several classes declare the name, one does, or a subclass overrides it.

class X {
  m(x: number): string {
    return "X" + typeof x
  }
}
class Y {
  m(x: number): string {
    return "Y" + typeof x
  }
}
const objs: any[] = [new X(), new Y()]
for (const o of objs) console.log(o.m("3"))
const ox: any = new X()
console.log(ox.m("4"))
const f: any = ox.m
console.log(f.call(ox, "5"))
class Z {
  only(x: number): string {
    return "Z" + typeof x
  }
}
const oz: any = new Z()
console.log(oz.only("6"))
class W extends X {
  m(x: number): string {
    return "W" + typeof x
  }
}
const ow: any = new W()
console.log(ow.m("7"))
