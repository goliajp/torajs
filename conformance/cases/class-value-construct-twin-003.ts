// An any-lane value stored into a `boolean` or `string` field keeps
// the value it is (§10.1.9.2 [[Set]] stores V): the slot takes a value
// of its own kind, and a value of another kind is read back as passed.
// The same holds when the store runs inside the twin a class value's
// construction takes (`const K: any = D; new K(0)`).
class C {
  b: boolean;
  n: number;
  s: string;
  constructor(b: any, n: any, s: any) {
    this.b = b;
    this.n = n;
    this.s = s;
  }
  show(): string {
    return (this.b ? "yes" : "no") + "/" + (this.n + 1) + "/" + this.s;
  }
}
const f: any = false;
const c = new C(f, 2, 3);
console.log(c.b, c.show(), typeof c.s, c);
const c2 = new C(0, "4", true);
console.log(c2.b, c2.show(), typeof c2.b, typeof c2.n, typeof c2.s);
const c3 = new C(true, 1, "ok");
console.log(c3.b, c3.show(), c3);

class D {
  b: boolean;
  t: string;
  constructor(b: boolean, t: string) {
    this.b = b;
    this.t = t;
  }
  show(): string {
    return (this.b ? "yes" : "no") + ":" + this.t;
  }
}
const K: any = D;
const d = new K(false, "x");
const d2 = new K(0, 12);
const d3 = new K("", null);
const d4 = new K(true, "y");
console.log(d.b, d.show(), d2.b, d2.show(), d3.show(), d4.show());
console.log(d, d2, d instanceof D, d2 instanceof D);
