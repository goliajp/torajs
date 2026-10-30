// A plain subclass of one instance keeps its own layout readable
// while the program also mints another instance of the root, and a
// method body loops over `this` of both instances.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  count(n: number): number {
    let s = 0;
    for (let i = 0; i < n; i++) s += (this.v as any) === 0 ? 1 : i;
    return s;
  }
}
class A extends Box<number> {
  scale(k: number): number { return this.v * k; }
}
const a = new A(1.5);
console.log(a.v, a.get(), a.scale(2), a.count(10));
const b = new Box<any>("s");
console.log(b.v, b.get(), b.count(10));
const c = new Box<number>(0);
console.log(c.count(10));
const views: Box<any>[] = [a, b, c];
for (const x of views) console.log(x.count(4), x.get());
