// arguments.length in a method with a default parameter counts the
// arguments the caller passed (§10.4.4.6), whether the method goes
// through super or not, on its own instances and through `.call` /
// `.apply` on a foreign receiver
class A {
  k(x: any) { return "A" + arguments.length; }
}
class B extends A {
  k(x: any, y: any = 3) { return arguments.length + super.k(x); }
}
class D {
  a: number = 1;
  k(x: any, y: any = 3) { return "D" + arguments.length + ":" + y + ":" + this.a; }
}
const b = new B();
console.log(b.k(1), b.k(1, 2), b.k(1, 2, 3));
console.log(B.prototype.k.call({}, 1, 2, 3));
console.log(B.prototype.k.call({}, 1), B.prototype.k.apply({}, [1, 2]));
const d = new D();
console.log(d.k(1), d.k(1, 2, 3));
console.log(D.prototype.k.call({ a: 6 }, 1), D.prototype.k.call({ a: 6 }, 1, 2, 3, 4));
console.log(D.prototype.k.apply({ a: 5 }, [1, undefined]));
const o: any = Object.create(b);
console.log(o.k(1), o.k(1, 2, 3, 4));
