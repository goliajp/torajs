class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  tag(): string { return "box"; }
}
class W<U> extends Box<U[]> {
  tag(): string { return "w"; }
}
const w = new W<number>([1, 2]);
console.log(w.get().length, w.tag());
const nb = new Box<number>(0.5);
console.log(nb.get(), nb.tag());
