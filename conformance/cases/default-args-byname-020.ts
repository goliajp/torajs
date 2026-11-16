// a literal default runs on every way of reaching the method
class C {
  m(v = 5) {
    return v;
  }
}
const c = new C();
const f = C.prototype.m;
console.log(c.m(), (c as any).m(), C.prototype.m(), C.prototype.m.call({}));
console.log(C.prototype.m.apply({}, []), C.prototype.m.bind(null)(), f());
console.log(c.m(undefined), C.prototype.m.call({}, undefined), c.m(1));
