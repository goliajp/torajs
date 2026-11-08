// super in a static method's parameter defaults runs with the call's
// receiver, a subclass included
class P {
  static tag = "P";
  static swho() { return "swho:" + this.tag; }
}
class A extends P {
  static tag = "A";
  static m(d = super.swho()) { return d + "|" + super.swho(); }
  static *sg(d = super.swho()) { yield d; yield super.swho(); }
}
class B extends A { static tag = "B"; }
console.log(A.m(), B.m());
console.log([...A.sg()].join(","));
