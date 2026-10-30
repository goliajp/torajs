class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class Bare extends Box {
  tag(): string { return "bare"; }
}
const b = new Bare(7);
console.log(b.get(), b.tag());
const xs: Box<any>[] = [new Box<any>("s"), b, new Bare("t")];
for (const x of xs) console.log(x.get(), x.tag());
const ns: Box<number>[] = [new Box<number>(2.5)];
for (const x of ns) console.log(x.get() * 2, x.tag());
