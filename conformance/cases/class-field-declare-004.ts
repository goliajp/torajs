// a `declare` field's mark belongs to its class declaration: a class
// expression nested in another member's computed key keeps its mark to
// itself, and a class cloned with the body around it keeps it too
class A {
  z: number = 3;
}
class C {
  m = 2;
  [(class extends A {
    declare z: number;
  },
  "k")] = 1;
}
console.log(new C().k, new C().m, Object.keys(new C()).join(","));

class B {
  x: number | string = 5;
}
function* gen(o: { a: number }) {
  class D extends B {
    declare x: number;
    f() {
      return this.x;
    }
  }
  yield new D().f() + o.a;
}
for (const v of gen({ a: 1 })) console.log(v);
const loose: any = { a: 2 };
for (const v of gen(loose)) console.log(v);
