// a default reading this reads the receiver the call passed
class C {
  m(a: any = this) {
    return a;
  }
  n(a = this) {
    return a;
  }
}
const o = {};
const c = new C();
console.log(C.prototype.m.call(o) === o, C.prototype.n.call(o) === o);
console.log(c.m() === c, c.n() === c, (c as any).n() === c);
