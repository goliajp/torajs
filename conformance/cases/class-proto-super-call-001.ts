// super.m() reads m off the home object's prototype when the call
// runs (§13.3.7.3, §13.3.6.1): a method written onto the parent's
// prototype after the classes were defined is what the call finds,
// through two levels of super and with the current `this`.
class A {
  tag = "a";
  m(x: number): string {
    return "A:" + x;
  }
}
class B extends A {
  m(x: number): string {
    return "B>" + super.m(x + 1);
  }
}
class C extends B {
  m(x: number): string {
    return "C>" + super.m(x + 1);
  }
}
const c = new C();
console.log(c.m(0));
(A.prototype as any).m = function (this: A, x: number) {
  return "A2(" + this.tag + "," + x + ")";
};
console.log(c.m(0));
(B.prototype as any).m = function (x: number) {
  return "B2:" + x;
};
console.log(c.m(0));
console.log(new B().m(5));
