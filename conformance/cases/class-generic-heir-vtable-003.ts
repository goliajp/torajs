class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class W<U> extends Box<string> {
  u: U;
  constructor(u: U) { super("w"); this.u = u; }
  tag(): string { return "w:" + this.u; }
}
const nb = new Box<number>(0.5);
console.log(nb.get(), nb.tag());
const w = new W<number>(2.5);
console.log(w.get(), w.tag());
const ss: Box<string>[] = [new Box<string>("s"), w, new W<boolean>(true)];
for (const x of ss) console.log(x.get().length, x.get(), x.tag());
