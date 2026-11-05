// one name shared by unrelated classes at one parameter count and
// overridden within a tree at another: each group binds its own default
class A {
  m(x = 1): string {
    return "A" + x;
  }
}
class B {
  m(x = 2): string {
    return "B" + x;
  }
}
class C {
  m(x: number, y = 10): number {
    return x + y;
  }
}
class D extends C {
  m(x: number, y = 20): number {
    return x + y;
  }
}
class E extends D {
  m(x: number, y = 30): number {
    return x + y;
  }
}
const c: C = new D();
console.log(new A().m(), new B().m(), c.m(1), c.m(1, 2));
function viaC(c: C): number {
  return c.m(1);
}
function viaA(a: A): string {
  return a.m();
}
console.log(viaC(new D()), viaC(new C()), viaC(new E()), viaA(new B()), viaA(new A()));
const h: any = new D();
const held = new Map<string, any>();
held.set("d", new D());
held.set("c", new C());
console.log(h.m(1), (held.get("d") as C).m(1), (held.get("c") as C).m(1));
const cs: C[] = [new C(), new D(), new E()];
let s = "";
for (const it of cs) s += it.m(2) + " ";
console.log(s);
