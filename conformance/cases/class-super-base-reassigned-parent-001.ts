// a reassigned parent binding keeps the super base the class was
// defined with (§13.3.7); a constructor calls super statically
let Base: any = class {
  a: number = 1;
  m() { return "B" + this.a; }
  get g() { return "Bg" + this.a; }
};
(Base.prototype as any).d = "Bd";
class C extends Base {
  m() { return "C/" + super.m() + "/" + super.d; }
  get g() { return "Cg/" + super.g; }
}
Base = class { m() { return "other"; } };
const c = new C();
console.log(c.m(), c.g);
const o: any = Object.create(c);
o.a = 9;
console.log(o.m(), o.g);
class P2 { a: number = 1; m() { return "P2" + this.a; } }
class D extends P2 {
  m() {
    const P2 = 0;
    return "D/" + super.m() + P2;
  }
  constructor() { super(); console.log("ctor", super.m()); }
}
const d = new D();
const od: any = Object.create(d);
od.a = 4;
console.log(d.m(), od.m(), D.prototype.m.call({ a: 6 }));
