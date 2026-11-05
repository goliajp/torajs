// a method value read off an instance and called with another receiver
class B { x: number = 2; }
class C { x: number = 1; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const b = new B();
const c = new C();
c.setX(4);
const m = c.setX;
m.call(b, v);
console.log(c.x);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
