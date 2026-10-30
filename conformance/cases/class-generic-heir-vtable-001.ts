// A non-generic subclass of a generic base inherits the base's method
// without overriding it: its vtable row has no type-argument suffix of
// its own, so the inherited slot resolves through the heritage
// (`A extends Box<number>` → `Box<number>`'s `get`).
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
}
class A extends Box<number> {}
class B extends Box<number> {
  get(): number { return this.v * 7; }
}
const xs: Box<number>[] = [new A(1), new B(1)];
let line = "";
for (const x of xs) line += x.get() + " ";
console.log(line.trim());
