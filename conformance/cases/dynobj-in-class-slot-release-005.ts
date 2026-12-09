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
async function g(s: string): Promise<C> { return JSON.parse(s); }
async function f(s: string): Promise<void> {
  const h = new H(await g(s));
  console.log("t", h.tag);
}
f(S).then(() => console.log("done"));
console.log("end");
