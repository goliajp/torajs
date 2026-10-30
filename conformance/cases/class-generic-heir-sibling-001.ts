// An unrelated class declaring a method of the same name sends
// `new A(3).get()` through the dispatch by name, whose row for `A`
// is the generic base's all-`any` body; `A`'s instance keeps `v` as
// a float (`A extends Box<number>`).
class Other {
  get(): string { return "other"; }
}
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class A extends Box<number> {}
console.log(new A(3).get(), new A(5).get(), new A(0.5).get(), new A(100).get());
console.log(new Other().get());
