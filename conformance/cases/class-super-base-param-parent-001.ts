// a method, setter or constructor whose parameter takes the parent
// class name still reads super off the home object's prototype
// (§13.3.7), on its own instances and through a foreign receiver
class P {
  a: number = 1;
  m() { return "P" + this.a; }
  set s(v: any) { (this as any).last = "Ps" + v; }
  get g() { return "Pg" + this.a; }
}
class C extends P {
  tag: string;
  constructor(P: any) {
    super();
    this.tag = "c" + P + super.m();
  }
  m(P: any) {
    return super.m() + "/" + P;
  }
  set s(P: any) {
    super.s = P;
  }
  n(x: any, { P }: any) {
    return super.m() + "/" + x + P;
  }
}
const c = new C(4);
console.log(c.tag, c.m(5), c.n(1, { P: 2 }));
c.s = 7;
console.log((c as any).last);
const o: any = Object.create(c);
o.a = 9;
console.log(o.m(6), o.n(3, { P: 8 }));
console.log(C.prototype.m.call({ a: 3 }, "x"));
console.log(C.prototype.n.call({ a: 2 }, "y", { P: "z" }));
