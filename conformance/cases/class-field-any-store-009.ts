// an any value holding an instance of another class, in a class type
class C { x: number; constructor(x: number) { this.x = x; } }
class D { x: number = 3; }
const v: any = JSON.parse('"pv"');
const anyC: any = new C(v);
const d2: D = anyC;
console.log(d2.x, typeof d2.x);
const d3 = anyC as D;
console.log(d3.x, typeof d3.x);
