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
function pick<T>(k: boolean, v: T): Box<T> { return k ? new Sub<T>(v) : new Box<T>(v); }
const s = pick<string>(true, "hi");
const b = pick<boolean>(false, true);
const y: Box<any> = s;
const z: Box<any> = b;
console.log(y.get(), typeof y.get(), z.get(), typeof z.get());
y.set("yo");
z.set(false);
console.log(s.get(), b.get(), s.v, b.v);
const a = pick<any>(true, "k");
const t: Box<string> = a;
const u: Box<boolean> = pick<any>(false, false);
console.log(t.get(), typeof t.get(), u.get(), typeof u.get());
t.set("m");
u.set(true);
console.log(a.get(), u.get(), t.v, u.v);
