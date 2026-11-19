// A class extending a class whose heritage is an expression: the
// parent is a value made at run time, and the child inherits its
// fields, its constructor through `super(...)`, its methods, and
// `instanceof` sees both (§15.7.14).
function mix() {
  return class {
    x = 1;
    base() {
      return "base";
    }
  };
}
class A extends mix() {}
class B extends A {
  y = 2;
}
const b = new B();
console.log(b.x, b.y);
class C extends A {
  z: number;
  constructor(z: number) {
    super();
    this.z = z;
  }
}
console.log(new C(5).z, new C(6).x);
class D extends A {
  base() {
    return "own " + super.base();
  }
}
console.log(new D().base());
console.log(b instanceof A, b instanceof B, new D() instanceof B);
