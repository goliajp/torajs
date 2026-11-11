// A method deleted from the class prototype is gone: the call finds
// the parent's method, or nothing and throws a TypeError (§13.3.6.2
// EvaluateCall step 4).
class A {
  k() {
    return "A";
  }
}
class B extends A {
  k() {
    return "B";
  }
}
class C {
  m() {
    return 1;
  }
}
const b = new B();
const c = new C();
delete (B.prototype as any).k;
console.log(b.k(), (b as any).k());
delete (C.prototype as any).m;
try {
  c.m();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
try {
  (c as any).m();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof TypeError);
}
