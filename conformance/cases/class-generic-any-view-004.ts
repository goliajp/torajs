// A call through the vtable slot of a `Box<any>` view, overridden in
// the chain, reaching rows of `Box<number>` instances whose `get`
// answers a float.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class Sub<T> extends Box<T> {
  get(): T { console.log("sub"); return this.v; }
}
const n = new Box<number>(1.5);
const xs: Box<any>[] = [n, new Sub<any>("s"), new Sub<number>(2.5)];
for (const x of xs) console.log(x.get(), x.v);
function f(b: Box<any>) { return b.get(); }
console.log(f(n), f(new Sub<number>(4.5)));
class A extends Box<number> {}
const ys: Box<any>[] = [new A(7.5)];
for (const y of ys) console.log(y.get(), y.v);
