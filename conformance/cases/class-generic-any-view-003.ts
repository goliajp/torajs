// Writes through a `Box<any>` view land in the `Box<number>` instance
// it holds, a non-number one included, and its own reads see them.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  set(x: T) { this.v = x; }
}
const n = new Box<number>(1);
const y: Box<any> = n;
y.v = 7;
console.log(n.v, y.v);
y.set(9);
console.log(n.get(), y.get());
y.v += 1;
y.v++;
console.log(n.v, y.v);
y.v = "s";
console.log(n.v, y.v);
