class C {
  a: any;
  b: boolean;
  constructor(a: any, b: boolean) {
    this.a = a;
    this.b = b;
  }
}
class H {
  c: C;
  tag: string;
  constructor(c: C) {
    this.c = c;
    this.tag = "h";
  }
}
function trig(v: any): void {
  const box: { c: C } = v;
  console.log("trig", box.c.b);
}
trig({ c: new C(0, false) });
const S = '{"a":1,"b":true}';
class HB {
  xs: C[];
  one: C;
  constructor() { this.xs = [new C(0, false), new C(1, true)]; this.one = new C(0, false); }
}
function f(s: string): void {
  const h = new HB();
  h.xs.splice(0, 0, JSON.parse(s));
  console.log("t", h.xs.length, h.one.b);
}
f(S);
console.log("end");
