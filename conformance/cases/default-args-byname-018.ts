// a default on a parameter annotated unknown runs on the prototype and
// through call
const base = { v: 7 };
let next = 8;
class C {
  m(v: unknown = base.v) {
    return v;
  }
  n(v: unknown = next) {
    return v;
  }
}
console.log(C.prototype.m(), C.prototype.m.call({}), new C().m(), new C().m(3));
next = 9;
console.log(C.prototype.n(), C.prototype.n.call({}), new C().n(), (new C() as any).n());
