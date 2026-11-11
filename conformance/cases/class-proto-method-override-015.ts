// A bulk writer read as a value still reaches a class prototype:
// Reflect.set held in a binding and called through .call.
class C {
  m() {
    return 1;
  }
}
class D {
  n() {
    return 10;
  }
}
const c = new C();
const d = new D();
const s = Reflect.set;
s(C.prototype, "m", () => 3);
console.log(c.m(), (c as any).m());
Reflect.set.call(null, D.prototype, "n", () => 30);
console.log(d.n(), (d as any).n());
