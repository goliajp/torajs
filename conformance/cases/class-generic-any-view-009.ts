// Every way a value of one instance reaches a binding of another:
// `Object.values` of a `Box<number>` binding holding a `Box<any>`
// instance, closures reading and writing through a captured view, a
// view's methods in both directions, and a union of two instances.
class Box<T> {
  v: T;
  w: T;
  constructor(v: T, w: T) { this.v = v; this.w = w; }
  get(): T { return this.v; }
  twice(): string { return `${this.v}${this.w}`; }
  set(x: T): void { this.v = x; }
  has(): boolean { return this.v !== undefined; }
}
const a = new Box<any>(2.5, 3.5);
const b: Box<number> = a;
console.log(Object.values(b).join(","));
for (const x of Object.values(b)) console.log(x + 1);
console.log(b.get() + 1, b.twice(), b.has());
const n = new Box<number>(1.5, 0.5);
const y: Box<any> = n;
const f = () => y.get();
const g = (k: number) => { y.v = k; return y.v; };
console.log(f(), g(4.5), n.v, n.get());
y.set(7);
console.log(n.v, y.twice(), y.has());
const xs: Box<any>[] = [n, new Box<any>("s", "t")];
for (const x of xs) console.log(x.get(), x.twice());
let u: Box<number> | Box<any> = xs[1];
if (Math.random() < 2) u = n;
console.log(u.v, u.get());
