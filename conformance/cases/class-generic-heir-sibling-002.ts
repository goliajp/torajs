// The same with an overriding sibling heir: direct and polymorphic
// calls of `get` on `A extends Box<number>`, beside an unrelated
// `Other.get`.
class Other {
  get(): string { return "other"; }
}
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class A extends Box<number> {}
class B extends Box<number> {
  get(): number { return this.v * 7; }
}
const a = new A(3);
console.log(a.v, a.get());
const xs: Box<number>[] = [new Box<number>(1.5), new B(2), a];
for (const x of xs) console.log(x.v, x.get());
console.log(new Other().get());
