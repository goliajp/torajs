// a method of one class called with an instance of another as `this`
class B { x: number = 2; }
class C { x: number = 1; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const b = new B();
C.prototype.setX.call(b, v);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
