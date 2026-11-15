// a default reading an earlier parameter runs on every way of reaching
// the method
class C {
  m(a: any, b = () => a) {
    return b();
  }
  n(k: number, j: number = k + 1) {
    return j;
  }
}
console.log(C.prototype.m.call({}, 3), (new C() as any).m(4), new C().m(5));
console.log(C.prototype.n.call({}, 5), new C().n(6), (new C() as any).n(7));
