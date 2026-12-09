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
function mkH(s: string): H {
  const c = JSON.parse(s) as C;
  return new H(c);
}
function f(s: string): void {
  const h = mkH(s);
  console.log("a", h.c.a, h.tag);
}
f(S);
console.log("end");
