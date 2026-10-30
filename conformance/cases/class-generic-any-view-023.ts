class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get val(): T { return this.v; }
}
class Sub<T> extends Box<T> {
  get val(): T { return this.v; }
}
const a = new Sub<any>("s");
const w: Box<number> = a;
const b = new Box<number>(1.5);
console.log(b.val + 1);
const c = new Sub<number>(2.5);
console.log(c.val + 1);
console.log("end");
