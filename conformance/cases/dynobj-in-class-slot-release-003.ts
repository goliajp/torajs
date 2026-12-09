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
const S = '{"a":1,"b":true,"z":3}';
function mkH(s: string): H {
  const c = JSON.parse(s) as C;
  return new H(c);
}
const keep: H[] = [];
let bad = 0;
for (let i = 0; i < 3000; i++) {
  const h = mkH(S);
  if (h.tag !== "h") bad++;
  keep.push(new H(new C(i, true)));
  const o: any = JSON.parse('{"x":' + i + ',"y":"s' + i + '"}');
  if (o.x !== i || o.y !== "s" + i) bad++;
}
for (let i = 0; i < keep.length; i++) {
  if (keep[i].c.a !== i || keep[i].tag !== "h" || keep[i].c.b !== true) bad++;
}
console.log("bad", bad, keep.length);
console.log("end");
