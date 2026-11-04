// an object type cast into a class type
class C { x: number; constructor(x: number) { this.x = x; } }
class D { x: number = 3; }
const v: any = JSON.parse('"pv"');
const c = new C(v);
function idt<T>(z: T): T { return z; }
const o: { x: number } = idt(c);
const d = o as D;
console.log(d.x, typeof d.x);
