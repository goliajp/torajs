// `arguments.length` counts the call that reached the body (§10.4.4.6)
// when the method goes through `super`, on the class's own instances,
// through the vtable slot, and through a foreign receiver that runs
// the method's receiver-polymorphic twin
class A {
  a: number = 1;
  m(x?: number, y?: number) {
    return this.a * 10 + arguments.length;
  }
  k(x: number, y?: number) {
    return "A" + arguments.length + ":" + y + ":" + this.a;
  }
}
class B extends A {
  m(x?: number, y?: number) {
    return arguments.length * 1000 + super.m(x) + super.m();
  }
  k(x: number, y?: number) {
    return "B" + arguments.length + "/" + super.k(x, y) + "/" + super.k(x);
  }
  t() {
    return super.m(1, 2) + "," + arguments.length;
  }
}
class C extends B {
  m(x?: number, y?: number) {
    return arguments.length * 100000 + super.m(x, y);
  }
}
const b = new B();
console.log(b.m(), b.m(1), b.m(1, 2), b.t(), b.t(9));
console.log(b.k(1), b.k(1, 5));
const a: A = new C();
console.log(a.m(), a.m(1), a.k(3));
const r: any = a;
console.log(r.m(1, 2, 3), r.k(1, 2, 3));
const o: any = Object.create(b);
o.a = 7;
console.log(o.m(), o.m(1, 2), o.k(4), o.t(1, 2, 3));
console.log(B.prototype.m.call({ a: 5 }, 1), B.prototype.k.call({ a: 6 }, 1, 2, 3));
console.log(C.prototype.m.call({ a: 2 }), C.prototype.m.apply({ a: 3 }, [1, 2]));
