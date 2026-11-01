// A class type takes an instance of another class that has every member
// it declares: methods the instance inherits count, Object.prototype's
// included, and so does a subclass's.
class N {
  x = 1;
  toString(): string {
    return "N";
  }
}
class P {
  x = 2;
}
const n: N = new P();
console.log(String(n) === "[object Object]", n.x);

class A<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
  get(): T {
    return this.v;
  }
}
class B<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
  get(): T {
    return this.v;
  }
}
const ab: A<number> = new B<number>(3);
console.log(ab.get(), ab.v);

class S {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class Sub extends S {
  y = 5;
}
const s: S = new Sub();
console.log(s.sum());
