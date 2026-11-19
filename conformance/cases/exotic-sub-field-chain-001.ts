// A subclass of an exotic subclass: each level defines its own fields
// right after its own super() returns; a redeclared field is defined
// again in place.
class Base extends Map<string, number> {
  a = 1;
  b = "base";
  constructor(entries?: [string, number][]) {
    super(entries);
  }
}
class Mid extends Base {
  c = this.a + 1;
  b = "mid";
}
class Leaf extends Mid {
  d: number;
  e = Object.keys(this).join(",");
  constructor() {
    super([["k", 9]]);
    this.d = this.size;
  }
}
const l = new Leaf();
console.log(Object.keys(l).join(","), l.a, l.b, l.c, l.d, l.e, l.get("k"));
console.log(l instanceof Mid, l instanceof Base, l instanceof Map);

class A1 extends Array<number> {
  x = 1;
}
class A2 extends A1 {
  y = this.length;
}
const a = new A2(4, 5);
console.log(a.length, a.x, a.y, Object.keys(a).join(","));
