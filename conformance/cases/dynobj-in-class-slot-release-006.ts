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
const S = '{}';
class D extends C {
  constructor(v: any) {
    super(0, false);
    return v;
  }
}
function f(s: string): void {
  const h = new H(new D(JSON.parse(s)));
  console.log("t", h.tag);
}
f(S);
console.log("end");
