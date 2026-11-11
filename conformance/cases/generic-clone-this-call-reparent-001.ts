// this.n() inside a generic method, on an instance whose prototype was
// replaced: the call reads n through the instance's current chain
class A {
  n(): string {
    return "A.n";
  }
  m<T>(x: T): string {
    return this.n() + String(x);
  }
  k(x: number): string {
    return this.n() + String(x);
  }
}
const a = new A();
const P: any = Object.create(A.prototype);
P.n = function () {
  return "P.n";
};
Object.setPrototypeOf(a, P);
console.log("generic method", a.m<number>(1), a.m<string>("s"));
console.log("plain method", a.k(2));
