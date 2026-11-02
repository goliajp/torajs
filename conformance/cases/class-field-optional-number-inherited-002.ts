// an inherited optional field a subclass redeclares keeps the parent's
// slot encoding: `x?: number` over `x?: number | undefined` is the
// parent's boxed slot, read and written through either class's view
class C {
  x?: number | undefined;
  get() {
    return this.x;
  }
}
class D extends C {
  x?: number;
  constructor() {
    super();
    this.x = 5;
  }
  bump() {
    this.x = (this.x ?? 0) + 0.5;
  }
}
const d = new D();
console.log(d.get(), d.x, (d as C).x);
d.bump();
console.log(d.get(), d.x);
d.x = undefined;
console.log(d.get(), d.x === undefined);
class E extends D {
  x?: number;
}
const e = new E();
console.log(e.get(), e.x);
e.x = 2.25;
function rd(o: C) {
  return o.x;
}
console.log(rd(e), e.get(), e.x);
class F {
  y: number | undefined = 3;
}
class G extends F {
  y?: number;
  half() {
    return (this.y ?? 0) / 2;
  }
}
const g = new G();
console.log(g.y, g.half(), (g as F).y);
g.y = 9;
console.log(g.half(), (g as F).y);
