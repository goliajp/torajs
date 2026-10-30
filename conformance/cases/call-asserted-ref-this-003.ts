// A type asserted on a `super.m` read keeps the Reference (§13.2.10,
// §13.3.7): the call reads the method off the parent and calls it with
// the current `this`, as `super.m()` does.
type F = () => string;
type G = (n: number) => string;
class B {
  t = "b";
  static label = "B";
  m(): string {
    return "B.m:" + this.t;
  }
  add(n: number): string {
    return this.t + n;
  }
  static sm(): string {
    return "B.sm:" + this.label;
  }
}
class K extends B {
  static label = "K";
  constructor() {
    super();
    this.t = "k";
  }
  m(): string {
    return "K.m";
  }
  viaSuper(): string {
    return (super.m as F)();
  }
  viaSuperArgs(): string {
    return (super.add as G)(7) + (super.add as unknown as G)(8);
  }
  plain(): string {
    return super.m();
  }
  static viaStatic(): string {
    return (super.sm as F)();
  }
}
const k = new K();
console.log(k.viaSuper());
console.log(k.viaSuperArgs());
console.log(k.plain());
console.log(K.viaStatic());
