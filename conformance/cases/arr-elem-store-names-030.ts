// a subclass instance stored by splice into an annotated array of its base class
class A {
  a: number;
  constructor(a: number) {
    this.a = a;
  }
  f(): string {
    return "A" + this.a;
  }
}
class B extends A {
  b: number = 9;
  f(): string {
    return "B" + this.a + this.b;
  }
}
const xs: A[] = [new A(1), new A(2)];
xs.splice(1, 0, new B(5), new B(6));
console.log(xs.length, xs.map((x) => x.f()).join(","), xs[1] instanceof B, xs[1].a);
