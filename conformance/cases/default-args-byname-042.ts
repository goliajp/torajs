// more ways to reach a method without a call site that knows it:
// Reflect.apply, Function.prototype.call.call, a detached private
// method, an inherited method through any, an object literal method
// through any
const tag = "t";
class C {
  m(f = () => tag) {
    return f();
  }
  #p(f = () => tag + "p") {
    return f();
  }
  q() {
    const g = this.#p;
    return g.call(this);
  }
}
class D extends C {}
class E extends D {}
console.log(Reflect.apply(C.prototype.m, {}, []), Function.prototype.call.call(C.prototype.m, {}));
console.log(new C().q(), (new E() as any).m());
const o = {
  m(f = () => tag + "o") {
    return f();
  },
};
console.log((o as any).m());
