// a subclass redeclares an inherited field of the same type
class A {
  x = 1;
  s: string = "a";
  get() { return this.x + ":" + this.s; }
}
class B extends A {
  x = 7;
  s: string = "b" + this.x;
}
class C extends B {
  x: number = this.x * 2;
}
class D extends A {
  seen = this.x;
  x = 5;
}

const b = new B();
console.log(b.get(), b.x, Object.keys(b).join(","));
const c = new C();
console.log(c.get(), c.x, Object.keys(c).join(","));
const d = new D();
console.log(d.get(), d.seen, Object.keys(d).join(","));
const as: A[] = [new A(), b, c, d];
console.log(as.map((v) => v.x).join(","));
function bump(a: A) { a.x += 10; return a.x; }
console.log(bump(c), c.x);
