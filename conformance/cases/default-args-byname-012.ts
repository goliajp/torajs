// a default with a side effect runs exactly once per call that leaves
// its argument out (or passes undefined), and never when one is given,
// whichever way the call reaches the method
let calls = 0;
const bump = () => ++calls;
class C {
  m(a = (() => bump())()) {
    return a;
  }
}
console.log(C.prototype.m(), calls);
console.log(C.prototype.m(10), calls);
console.log(C.prototype.m(undefined), calls);
console.log(C.prototype.m.call({}), calls);
console.log(C.prototype.m.call({}, 20), calls);
const f = C.prototype.m;
console.log(f(), calls);
console.log(f(30), calls);
class D extends C {
  n() {
    return super.m();
  }
}
console.log(new D().n(), calls);
console.log(new C().m(), calls);
console.log(new C().m(40), calls);
