// a default that closes over a top-level binding, on every way of
// reaching the method without an instance: the prototype, `call` with
// a plain object, a detached reference, and `super` from a subclass
const tag = "top";
let seen = 0;
class C {
  m(f = () => tag + ":" + ++seen) {
    return f();
  }
}
console.log(C.prototype.m());
console.log(C.prototype.m.call({}));
const g = C.prototype.m;
console.log(g());
class D extends C {
  m() {
    return "D>" + super.m();
  }
}
console.log(new D().m());
console.log(C.prototype.m(() => "given"));
console.log(seen);
