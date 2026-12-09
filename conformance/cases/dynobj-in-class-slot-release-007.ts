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
class HS extends H {
  extra: C;
  constructor(c: C) { super(c); this.extra = c; }
}
function f(s: string): void {
  const h = new HS(JSON.parse(s));
  console.log("t", h.tag);
}
f(S);
console.log("end");
