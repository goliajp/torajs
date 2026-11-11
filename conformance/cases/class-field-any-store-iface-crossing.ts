// An instance of one class reaches a value of another class type through
// a recursive interface, whose back-edge names no class. An any value
// stored into the first class's field is read as it is through the
// second class's type.
interface N {
  name: string;
  x: number;
  next: N | null;
}
class A {
  name: string;
  x: number;
  next: N | null;
  constructor(v: any, w: any) {
    this.name = v;
    this.x = w;
    this.next = null;
  }
}
class B {
  name: string;
  x: number;
  next: N | null;
  constructor() {
    this.name = "b";
    this.x = 1;
    this.next = null;
  }
}
class Holder {
  b: B;
  constructor(b: B) {
    this.b = b;
  }
}
function readB(p: B): string {
  return p.name + ":" + p.x;
}
const v: any = JSON.parse("5");
const w: any = JSON.parse('"s"');
const a = new A(v, w);
const h: N = { name: "h", x: 0, next: a };
console.log(readB(new B()));
console.log(readB(h.next!), typeof h.next!.name);
const hd = new Holder(h.next!);
console.log(hd.b.name, typeof hd.b.name, hd.b.x, typeof hd.b.x);
const bs: B[] = [new B()];
bs.push(h.next!);
for (const e of bs) console.log(e.name, typeof e.name, e.x, typeof e.x);
hd.b.name = "c";
console.log(hd.b.name, a.name, typeof a.name);
