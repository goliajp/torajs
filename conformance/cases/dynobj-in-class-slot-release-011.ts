class C {
  a: any;
  b: boolean;
  constructor(a: any, b: boolean) {
    this.a = a;
    this.b = b;
  }
}
class H {
  c: C | undefined;
  d: C | null;
  tag: string;
  constructor(c: C | undefined, d: C | null) {
    this.c = c;
    this.d = d;
    this.tag = "h";
  }
}
function trig(v: any): void {
  const box: { c: C } = v;
  console.log("trig", box.c.b);
}
trig({ c: new C(0, false) });
const S = '{"a":1,"b":true}';
function round(s: string, i: number): number {
  const own = new H(new C(i, true), new C(i, false));
  const none = new H(undefined, null);
  const dyn = new H(JSON.parse(s), JSON.parse(s));
  const mixed = new H(undefined, JSON.parse(s));
  let n = 0;
  if (own.c !== undefined && own.c.b) n = n + 1;
  if (none.c === undefined && none.d === null) n = n + 1;
  if (dyn.c !== undefined && dyn.c.a === 1) n = n + 1;
  if (mixed.c === undefined && mixed.d !== null && mixed.d.b) n = n + 1;
  return n;
}
let total = 0;
for (let i = 0; i < 2000; i = i + 1) total = total + round(S, i);
console.log("total", total);
console.log("end");
