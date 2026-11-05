// a member of an expected union that the instance is, or extends, binds
// the class's type parameters before another member's shape is read:
// `Aa<string>`'s `x` would fit `Zed`'s `x` with a `string`, but
// `Zed<number>` names `Zed` itself
class Aa<U> {
  x!: U;
  w = 0;
}
class Zed<T> {
  x!: T;
  z = true;
  set(v: T): this {
    this.x = v;
    return this;
  }
}

const v: Aa<string> | Zed<number> = new Zed();
if (v instanceof Zed) {
  v.set(41);
  console.log(v.x + 1, typeof v.x, v.z);
}

const back: Zed<number> | Aa<string> = new Zed();
if (back instanceof Zed) {
  console.log(back.set(5).x - 1);
}

function mk<T>(): Zed<T> {
  return new Zed();
}
const g: Aa<string> | Zed<number> = mk();
if (g instanceof Zed) {
  g.set(2);
  console.log(g.x * 3);
}

class Base<T> {
  x!: T;
}
class D<T> extends Base<T> {
  put(v: T): T {
    this.x = v;
    return v;
  }
}
const d: Aa<string> | Base<number> = new D();
if (d instanceof D) {
  console.log(d.put(6) * 7);
}

class Box<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
}
const b: Aa<string> | Box<number> = new Box(1);
if (b instanceof Box) {
  console.log(b.v + 1);
}

const plain: Aa<string> | Zed<number> = new Aa();
if (plain instanceof Aa) {
  plain.x = "aa";
  console.log(plain.x.length, plain.w);
}
