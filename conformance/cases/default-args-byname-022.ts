// the method actually called evaluates its own default, whatever the
// receiver's static type or the way the call reaches it
const ta = "A";
const tb = "B";
class A {
  m(f = () => ta) {
    return f();
  }
}
class B2 extends A {
  m(f = () => tb) {
    return f();
  }
}
const a: A = new B2();
console.log(a.m(), (a as any).m(), new A().m());
console.log(A.prototype.m.call(new B2()), B2.prototype.m.call(new A()));
