// The converse: a `Box<number>` binding holding a `Box<any>` instance
// whose value is a number.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
const a = new Box<any>(2.5);
const b: Box<number> = a;
console.log(b.v, b.get(), b.v + 1);
b.v = 4;
console.log(a.v, a.get());
