// Fields without an initializer are defined as undefined at their place
// in declaration order; a `declare` field defines nothing.
class M extends Map<number, number> {
  a = 1;
  b: any;
  c = 2;
  declare d: number;
  e?: number;
  f;
  g!: number;
  h = Object.keys(this).join(",");
}
const m = new M();
console.log(Object.keys(m).join(","), "|", m.h, "|", "d" in m, "g" in m, m.b, m.g);

class A extends Array<number> {
  x!: number;
  y = 5;
}
const a = new A();
console.log(a.length, Object.keys(a).join(","), a.x, a.y);

class T extends Uint8Array {
  first: string;
  second = "s";
  constructor() {
    super(2);
    console.log("ctor", Object.keys(this).join(","));
  }
}
console.log(Object.keys(new T()).join(","));
