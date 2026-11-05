// a method taken off its class and called on another object
class B { x: number = 2; }
class C { x: number = 1; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const b = new B();
(b as any).setX = C.prototype.setX;
(b as any).setX(v);
const o = { x: 3, setX: C.prototype.setX };
o.setX(v);
console.log(o.x, typeof o.x);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
