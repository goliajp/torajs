// A program that writes no class prototype keeps the declared getter,
// setter and super call; an object literal's accessors are its own.
class A {
  m(): string {
    return "A";
  }
}
class B extends A {
  n = 0;
  m(): string {
    return "B>" + super.m();
  }
  get x(): number {
    return this.n + 1;
  }
  set x(v: number) {
    this.n = v;
  }
}
const b = new B();
b.x = 4;
const o = {
  get y() {
    return 9;
  },
};
Object.defineProperty(o, "y", { get: () => 10 });
console.log(b.m(), b.x, (b as any).x, o.y);
