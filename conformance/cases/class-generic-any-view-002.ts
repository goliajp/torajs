// A `Box<any>[]` holding a `Box<number>` and a `Sub<any>` that
// overrides another method of the chain.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class Sub<T> extends Box<T> {
  tag(): string { return "sub"; }
}
const n = new Box<number>(1);
const xs: Box<any>[] = [n, new Sub<any>("s")];
for (const x of xs) console.log(x.get(), x.tag());
