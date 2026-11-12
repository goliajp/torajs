// A subclass's accessor replaced on its prototype is what a read
// through the parent's static type finds.
class A {
  get x(): number { return 1; }
}
class B extends A {
  get x(): number { return 2; }
}
Object.defineProperty(B.prototype, "x", { get() { return 3; } });
const a: A = new B();
console.log(a.x);
const b = new B();
console.log(b.x, (b as any).x, new A().x);
