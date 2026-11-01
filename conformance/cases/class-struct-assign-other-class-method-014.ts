// A generic class takes a generic twin whose method reads another
// field; the call runs the body of the class the instance was made
// from.
class A<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
  get(): T {
    return this.v;
  }
}
class C<T> {
  v: T;
  w: T;
  constructor(v: T, w: T) {
    this.v = v;
    this.w = w;
  }
  get(): T {
    return this.w;
  }
}
console.log("own", new A<number>(3).get());
const twin: A<number> = new C<number>(7, 8);
console.log("generic", twin.get());
