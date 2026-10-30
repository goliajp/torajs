class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  get(): T { return this.v; }
  x__ctor(): T { return this.v; }
}
const a = new Box<number>(2);
const b = new Box<number>(3);
const c = new Box<any>(1.5);
const w: Box<number> = c;
console.log(a.get() + b.get(), w.get(), w.x__ctor(), a.x__ctor());
let s = 0;
for (let i = 0; i < 3; i++) s += a.get() * i;
console.log(s);
