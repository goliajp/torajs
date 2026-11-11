// Inheritance: a write on the parent's prototype reaches a subclass
// that does not override the method, not one that does; a write on the
// subclass's prototype reaches calls through a parent-typed binding.
class A {
  m() {
    return "A";
  }
  k() {
    return "Ak";
  }
}
class B extends A {
  k() {
    return "Bk";
  }
}
class D extends A {}
const b = new B();
const d = new D();
const asA: A = b;
(A.prototype as any).m = () => "A2";
(A.prototype as any).k = () => "Ak2";
console.log(b.m(), d.m(), asA.m());
console.log(b.k(), d.k(), asA.k());
(B.prototype as any).k = () => "Bk2";
console.log(b.k(), asA.k(), d.k());
// an own property of the instance still wins over the prototype
(d as any).m = () => "own";
console.log(d.m(), new D().m());
