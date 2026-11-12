// super.m() inside an arrow, inside a constructor and inside a static
// method: the instance sites read the written prototype method, the
// static site reads the parent class object's own (unwritten) static.
class A {
  m(): string {
    return "A";
  }
  static s(): string {
    return "As";
  }
}
class B extends A {
  seen: string;
  constructor() {
    super();
    this.seen = super.m();
  }
  m(): string {
    const f = () => super.m() + "!";
    return "B>" + f();
  }
  static s(): string {
    return "Bs>" + super.s();
  }
}
console.log(new B().seen, new B().m(), B.s());
(A.prototype as any).m = () => "A2";
const b = new B();
console.log(b.seen, b.m(), B.s());
