// an optional number field a subclass inherits is one slot, whichever
// class's view writes or reads it
class C {
  x?: number;
  setX(v: number) {
    this.x = v;
  }
}
class D extends C {
  constructor() {
    super();
    this.x = 4;
  }
  put(v: number) {
    this.x = v;
  }
}
class E extends D {
  clear() {
    this.x = undefined;
  }
}
const d = new D();
const c: C = d;
console.log(d.x, c.x);
d.put(5.5);
console.log(d.x, c.x);
d.setX(6);
console.log(d.x, c.x);
function rd(o: C) {
  return o.x;
}
const e = new E();
console.log(rd(e), e.x);
e.put(-0.25);
console.log(rd(e), e.x === -0.25);
e.clear();
console.log(rd(e), e.x, e.x === undefined);
class Box<T> {
  v?: T;
}
class NumBox extends Box<number> {
  fill(n: number) {
    this.v = n * 2;
  }
}
const nb = new NumBox();
const b: Box<number> = nb;
console.log(nb.v, b.v);
nb.fill(1.5);
console.log(nb.v, b.v);
const plain = new D();
plain.x = 7;
console.log(rd(plain), (plain as C).x);
