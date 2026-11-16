// an override that declares no parameters shares the vtable slot with a
// method whose default closes over an outer name
const tag = "top";
class C {
  m(f = () => tag) {
    return f();
  }
}
class D extends C {
  m() {
    return "D";
  }
}
const c: C = new D();
console.log(C.prototype.m(), new C().m(), new D().m(), c.m());
