class A {
  x: number = 1;
  s: string = "a";
  f: boolean = true;
}
class B extends A {
  x: number;
  constructor() {
    super();
    this.x = 5;
  }
}
class D extends A {
  s: string;
  y: number = this.x + 1;
  x: number;
  z: string = typeof this.x;
  constructor(k: number) {
    super();
    this.x = k;
  }
}
class E extends A {
  f: boolean;
  x: number;
}
const b = new B();
console.log(b.x, b.s);
const d = new D(9);
console.log(d.x, d.s, d.y, d.z);
const e = new E();
console.log(e.x, e.f, e.s, Object.keys(e).join(","));
const all: A[] = [b, d, e];
for (const it of all) console.log(it.x + 1, it.s === undefined, it.f);
