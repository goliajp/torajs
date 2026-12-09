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
  console.log("trig");
}
trig(JSON.parse("{}"));
const S = '{"a":1,"b":true}';
function f(s: string): void {
  const h = new H(JSON.parse(s));
  console.log("t", h.tag);
}
f(S);
console.log("end");
