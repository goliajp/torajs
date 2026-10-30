// The parameter side of one slot across two instances of a generic
// chain: `set(x: T)` takes a float for `Cell<number>` and a pointer
// for `Cell<string>`.
class Cell<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  set(x: T): void { this.v = x; }
  show(): string { return "cell " + this.v; }
}
class Tagged<T> extends Cell<T> {
  set(x: T): void { this.v = x; console.log("tagged set"); }
}
const a: Cell<number>[] = [new Cell<number>(1), new Tagged<number>(2)];
const b: Cell<string>[] = [new Cell<string>("x"), new Tagged<string>("y")];
for (const c of a) { c.set(3.25); console.log(c.show()); }
for (const c of b) { c.set("z"); console.log(c.show()); }
