// After a write to a class prototype, the accessors and methods it
// did not touch still answer, a subclass reads the parent's replaced
// getter, a private accessor keeps working, a deleted getter answers
// undefined and `in` follows the prototype object (§13.10.1).
class A {
  #p = 4;
  get #pp(): number {
    return this.#p * 2;
  }
  get g(): number {
    return 7;
  }
  get h(): string {
    return "h";
  }
  m(): number {
    return 1;
  }
  priv(): number {
    return this.#pp;
  }
}
class B extends A {
  get k(): number {
    return this.g + 1;
  }
}
const a = new A();
const b = new B();
console.log(a.g, b.k, "m" in a, "g" in b);
(A.prototype as any).extra = 1;
console.log(a.g, (a as any).g, a.h, b.k, a.m(), a.priv(), "m" in a, "extra" in b);
Object.defineProperty(A.prototype, "g", {
  configurable: true,
  get() {
    return 70;
  },
});
console.log(a.g, b.g, b.k, (b as any).g);
delete (A.prototype as any).h;
delete (A.prototype as any).m;
console.log(a.h, (a as any).h, "h" in a, "m" in a, "g" in a);
