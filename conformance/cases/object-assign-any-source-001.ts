// Object.assign into a typed target from an `any` source, and from a
// source whose properties are `any`: the copy runs, and the target's
// fields read typed afterwards.
const src: any = JSON.parse('{"a": 5, "b": "x"}');
const t = { a: 1, b: "y", c: true };
const r = Object.assign(t, src);
console.log(t.a + 1, t.b.length, t.c, r === t);
const partial: any = JSON.parse('{"b": "only-b"}');
Object.assign(t, partial);
console.log(t.a * 10, t.b.toUpperCase(), t.c);
const none: any = null;
Object.assign(t, none, undefined as any);
console.log(t.a, t.b, t.c);
const s2: { a: any; b: any } = { a: 7, b: "seven" };
const u = { a: 0, b: "" };
Object.assign(u, s2);
console.log(u.a * 2, u.b + "!");
class P {
  x = 1;
  y = "p";
  sum(): number { return this.x + 100; }
}
const p = new P();
const patch: any = { x: 41 };
Object.assign(p, patch);
console.log(p.sum(), p.y);
const several: any[] = [{ a: 2 }, { a: 3, b: "z" }];
const v = { a: 0, b: "w" };
for (const s of several) Object.assign(v, s);
console.log(v.a + v.a, v.b);
function apply(o: { n: number }, d: any): number {
  Object.assign(o, d);
  return o.n + 1;
}
console.log(apply({ n: 1 }, { n: 9 }), apply({ n: 2 }, {}));
const w = { a: 1, b: "y" };
const odd: any = JSON.parse('{"a": "five", "z": 9}');
Object.assign(w, odd);
console.log(w.a, typeof w.a, w.b, (w as any).z);
const s3: { a: any } = { a: "str" };
const x = { a: 0 };
Object.assign(x, s3);
console.log(x.a, typeof x.a, JSON.stringify(w), JSON.stringify(x));
