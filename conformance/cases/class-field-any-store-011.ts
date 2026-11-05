// a method of one class applied to, or bound to, an instance of another
class B { x: number = 2; }
class C { x: number = 1; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const b = new B();
const b2 = new B();
C.prototype.setX.apply(b2, [v]);
console.log(b2.x, typeof b2.x);
const set = C.prototype.setX.bind(b);
set(v);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
