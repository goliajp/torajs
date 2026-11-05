// a map value of an object type cast into a class type
class C { x: number; constructor(x: number) { this.x = x; } }
class D { x: number = 3; }
const v: any = JSON.parse('"pv"');
const m = new Map<string, { x: number }>();
m.set("k", new C(v));
const d2 = m.get("k") as D;
console.log(d2.x, typeof d2.x);
