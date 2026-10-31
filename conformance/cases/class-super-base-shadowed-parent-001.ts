// a method body that binds its parent class name again still reads
// super off the home object's prototype (§13.3.7), on its own
// instances and through a foreign receiver
class P {
  a: number = 1;
  m() { return "P" + this.a; }
  get g() { return "Pg" + this.a; }
  x() { return 0; }
}
P.prototype.x = undefined as any;
(P.prototype as any).d = "Pd";
class C extends P {
  m() {
    const P = { prototype: { m() { return "local"; }, d: "localD" } };
    return super.m() + "/" + (super.d as any) + "/" + P.prototype.d;
  }
  get g() {
    const P = 5;
    return "C" + super.g + P;
  }
}
const c = new C();
console.log(c.m(), c.g);
const o: any = Object.create(c);
o.a = 9;
console.log(o.m(), o.g);
console.log(C.prototype.m.call({ a: 3 }));
