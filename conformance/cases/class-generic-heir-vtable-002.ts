// Non-generic heirs of two instances of one generic base, each
// inheriting some slots and overriding others, read through the
// static subclass type and through receivers of each instance.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class A extends Box<number> {}
class B extends Box<number> {
  get(): number { return this.v * 7; }
  tag(): string { return "b"; }
}
class S extends Box<string> {
  tag(): string { return "s"; }
}
const a = new A(3);
console.log(a.get(), a.tag());
const xs: Box<number>[] = [new A(1.5), new B(2), a];
for (const x of xs) console.log(x.get(), x.tag());
const ss: Box<string>[] = [new S("q"), new Box<string>("r")];
for (const x of ss) console.log(x.get(), x.tag());
