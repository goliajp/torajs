// A view of a generic subclass reads the subclass's own fields by the
// instance it holds: `Sub<any>`'s `w` is a boxed value where a
// `Sub<number>` instance keeps a float, and `P<T> extends Box<string>`
// lays `w` out by `P`'s own argument while its root's stays a string.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
}
class Sub<T> extends Box<T> {
  w: T;
  constructor(v: T, w: T) { super(v); this.w = w; }
}
const s = new Sub<number>(1.5, 2.5);
const y: Sub<any> = s;
console.log(y.v, y.w);
y.w = "z";
console.log(s.w, y.w);
class P<T> extends Box<string> {
  w: T;
  constructor(v: string, w: T) { super(v); this.w = w; }
}
const p = new P<number>("a", 2.5);
const q: P<any> = p;
console.log(q.v, q.w);
const r = new P<any>("b", "c");
console.log(r.w);
