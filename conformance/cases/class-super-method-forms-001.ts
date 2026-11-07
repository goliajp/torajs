// `super` in a class method's parameter defaults, and in generator and
// async methods (body and defaults): the base is the parent prototype
// and the receiver the instance
class A {
  tag = "a";
  method() { return "sup:" + this.tag; }
  get v() { return 7; }
  static s() { return "static"; }
}
class B extends A {
  plain(x = super.method(), y = super.v, z = super["method"]()) {
    return x + "|" + y + "|" + z;
  }
  *g(d = super.v) {
    yield d;
    yield super.method();
    yield super.v;
    yield super["method"]();
  }
  async m(x = super.method()) {
    return (await x) + "|" + super.v;
  }
  static *sg() {
    yield super.s();
  }
}
const b = new B();
console.log(b.plain());
for (const x of b.g()) console.log("g", x);
b.m().then((v) => console.log("async", v));
console.log(B.sg().next().value);
class C {
  *g() {
    yield super.toString === Object.prototype.toString;
  }
}
console.log(new C().g().next().value);
