// Object.prototype.isPrototypeOf stored in an unannotated top-level
// binding and called through .call / .apply / Reflect.apply from named
// functions and class methods (§20.1.3.4, §20.2.3.3, §20.2.3.1)
const p1 = Object.prototype.isPrototypeOf;
const p2 = Object.prototype.isPrototypeOf;
const p3 = Object.prototype.isPrototypeOf;
const p4 = Object.prototype.isPrototypeOf;
const p5 = Object.prototype.isPrototypeOf;
let p6 = Object.prototype.isPrototypeOf;
class A {}
class B extends A {}

function has(this: any, o: any): boolean {
  return typeof this === "function" && p1.call(this.prototype, o);
}
console.log(has.call(A, new B()), has.call(B, new A()), has.call(A, 3));

function viaApply(c: any, o: any): boolean {
  return p2.apply(c.prototype, [o]);
}
console.log(viaApply(A, new B()), viaApply(B, new A()), viaApply(A, 3));

function viaReflect(c: any, o: any): boolean {
  return Reflect.apply(p3, c.prototype, [o]);
}
console.log(viaReflect(A, new B()), viaReflect(B, new A()), viaReflect(A, 3));

class K {
  static has(c: any, o: any): boolean {
    return p4.call(c.prototype, o);
  }
  m(c: any, o: any): boolean {
    return p4.call(c.prototype, o);
  }
}
console.log(K.has(A, new B()), K.has(B, new A()), new K().m(A, new B()), new K().m(B, new A()));

function asValue(c: any, o: any): string {
  const q: any = p5;
  const b = p5.bind(c.prototype);
  return typeof p5 + " " + typeof q + " " + (p5 === Object.prototype.isPrototypeOf) + " " + p5.name + " " + p5.length + " " + q.call(c.prototype, o) + " " + b(o);
}
console.log(asValue(A, new B()), "|", asValue(B, new A()));

function viaLet(c: any, o: any): boolean {
  return p6.call(c.prototype, o);
}
console.log(viaLet(A, new B()), viaLet(B, new A()), viaLet(A, 3));
