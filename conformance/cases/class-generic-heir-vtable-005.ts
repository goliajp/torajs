class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class Mid<T> extends Box<T> {
  tag(): string { return "mid"; }
}
class Leaf extends Mid<string> {
  tag(): string { return "leaf"; }
}
const l = new Leaf("q");
console.log(l.get(), l.tag());
const xs: Box<string>[] = [new Box<string>("a"), new Mid<string>("b"), l];
for (const x of xs) console.log(x.get(), x.tag());
const ns: Box<number>[] = [new Box<number>(1.5), new Mid<number>(2)];
for (const x of ns) console.log(x.get() * 2, x.tag());
