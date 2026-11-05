// an instance whose prototype became another class's
class B { x: number = 2; }
class C { x: number = 1; setX(w: any) { this.x = w; } }
const v: any = JSON.parse('"s"');
const b = new B();
Object.setPrototypeOf(b, C.prototype);
(b as any).setX(v);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
