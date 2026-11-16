// defaults the callee alone can evaluate (a super property read, a
// delete) run in the callee on every way of reaching the method
class B {
  get v() {
    return "bv";
  }
}
class D extends B {
  m(a = super.v) {
    return a;
  }
}
const d = new D();
console.log(d.m(), (d as any).m(), D.prototype.m.call(d), d.m(undefined));
const o: any = { k: 1, j: 2 };
class E {
  m(a = delete o.k) {
    return a;
  }
}
console.log(E.prototype.m(), "k" in o, new E().m(), (new E() as any).m(false));
