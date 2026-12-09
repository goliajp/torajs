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
const S = '{"a":1}';
function mkH(s: string): H {
  const c = JSON.parse(s) as C;
  return new H(c);
}
let n = 0;
for (let i = 0; i < 200000; i++) {
  const h = mkH(S);
  if (h.tag === "h") n++;
}
console.log("n", n);
console.log("end");
