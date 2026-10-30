// A `Box<any>` binding holding `Box<number>` instances: the instance
// keeps `v` as a float, the binding's own layout as a boxed value, so
// its reads go by the instance it holds.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
const n = new Box<number>(1);
const f = new Box<number>(1.5);
const xs: Box<any>[] = [n, f];
for (const x of xs) console.log(x.get(), x.v);
const y: Box<any> = n;
console.log(y.get(), y.v);
