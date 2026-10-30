// Reflect.get of a field through a generic view that may hold an
// instance laying the field out otherwise reads it by [[Get]] on the
// instance the view holds, not at the view's own offset.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  peek(): T { return this.v; }
}
const n = new Box<number>(1.5);
const y: Box<any> = n;
console.log(Reflect.get(y, "v"), typeof Reflect.get(y, "v"));
const a = new Box<any>("s");
const w: Box<number> = a;
console.log(Reflect.get(w, "v"), typeof Reflect.get(w, "v"));
Reflect.set(y, "v", 9.5);
Reflect.set(w, "v", "t");
console.log(n.v, a.v, y.v, Reflect.has(w, "v"));
