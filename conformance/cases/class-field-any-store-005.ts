// an instance held by an object type, then admitted into another class type
class C { x: number; constructor(x: number) { this.x = x; } }
class D { x: number = 3; }
const v: any = JSON.parse('"pv"');
const o: { x: number } = new C(v);
const d: D = o;
console.log(d.x, typeof d.x);
