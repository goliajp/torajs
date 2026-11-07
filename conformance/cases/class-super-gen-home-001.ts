// class generator methods: the receiver reaches the parent's method,
// a static generator reads its parent off its own home, and the home
// is not read through a name the body can shadow
class A {
  tag = "a";
  static tag = "A";
  who() { return "who:" + this.tag; }
  get desc() { return "desc:" + this.tag; }
  static swho() { return "swho:" + this.tag; }
}
class B extends A {
  tag = "b";
  static tag = "B";
  *g(d = super.who()) { yield d; yield super.who(); yield super.desc; }
  *shadow() { const B = 0; yield super.desc + B; yield super["who"]() + B; }
  static *sg(d = super.swho()) { yield d; yield super.swho(); }
}
const b = new B();
console.log([...b.g()].join(","));
console.log([...b.shadow()].join(","));
console.log([...B.sg()].join(","));
class C extends B { static tag = "C"; tag = "c"; }
console.log([...new C().g()].join(","));
function make() {
  class K extends A {
    tag = "k";
    *g() { yield super.desc; }
  }
  return new K();
}
console.log(make().g().next().value, make().g().next().value);
const E = class extends A {
  tag = "e";
  *g(x = super.who()) { yield x + "|" + super.desc; }
};
console.log(new E().g().next().value);
