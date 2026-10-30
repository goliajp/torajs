class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
}
const a = new Box<any>("s");
const w: Box<number> = new Box<number>(1);
console.log(w.v + 1);
const k: Box<any> = a;
console.log(k.v + 1);
const m = new Box<number>(2.5);
let t = 0;
for (let i = 0; i < 3; i = i + 1) t = t + m.v;
console.log(t);
console.log(typeof a.v);
