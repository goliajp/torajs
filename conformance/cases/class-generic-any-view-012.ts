class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  set(x: T): void { this.v = x; }
}
const s = new Box<string>("hi");
const b = new Box<boolean>(true);
const y: Box<any> = s;
const z: Box<any> = b;
console.log(y.get(), typeof y.get(), z.get(), typeof z.get());
y.set("yo");
z.set(false);
console.log(s.get(), b.get(), s.v, b.v);
const a = new Box<any>("k");
const t: Box<string> = a;
const u: Box<boolean> = new Box<any>(false);
console.log(t.get(), typeof t.get(), u.get(), typeof u.get());
t.set("m");
u.set(true);
console.log(a.get(), u.get(), t.v, u.v);
