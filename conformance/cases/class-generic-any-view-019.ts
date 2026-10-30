// A view that holds no instance of its own: every row it reaches
// answers with another signature than the call through the view is
// emitted with, so the call goes by name even though the rows agree
// with each other.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  set(x: T): void { this.v = x; }
}
class Sub<T> extends Box<T> {
  get(): T { return this.v; }
  set(x: T): void { this.v = x; }
}
const ns: Box<number>[] = [new Box<number>(1.5), new Sub<number>(2.5)];
const ys: Box<any>[] = ns;
for (const y of ys) console.log(y.get(), typeof y.get());
ys[1].set(7.5);
ys[0].set(8.5);
console.log(ns[0].get(), ns[1].get(), ns[0].v, ns[1].v);
const bs: Box<boolean>[] = [new Box<boolean>(true), new Sub<boolean>(false)];
const zs: Box<any>[] = bs;
for (const z of zs) console.log(z.get(), typeof z.get());
zs[0].set(false);
console.log(bs[0].get(), bs[1].get());
