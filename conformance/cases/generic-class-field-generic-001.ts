class Box<T> { v: T; constructor(v: T) { this.v = v } get(): T { return this.v } }
class Holder<T> {
  inner: Box<T>;
  constructor(v: T) { this.inner = new Box(v) }
  get(): T { return this.inner.v }
  viaBox(): T { return this.inner.get() }
  reset(v: T): void { this.inner = new Box(v) }
}
class Outer<T> {
  h: Holder<T>;
  constructor(v: T) { this.h = new Holder(v) }
  deep(): T { return this.h.get() }
  deepField(): T { return this.h.inner.v }
}
const h = new Holder<number>(3);
console.log(h.get(), h.viaBox() + 1);
h.reset(40);
console.log(h.get() + 2);
h.inner = new Box(7);
console.log(h.get() * 3);
const s = new Holder("a");
console.log(s.get() + "b", s.viaBox().length);
const o = new Outer(5);
console.log(o.deep(), o.deepField() * 2);
o.h.reset(9);
console.log(o.deep() + o.deepField());
const os = new Outer<string>("x");
console.log(os.deep().toUpperCase(), os.deepField());
