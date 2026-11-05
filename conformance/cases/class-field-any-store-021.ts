// a function taking one class's instance, held as an any value and
// called with another class's instance, writes an any value into its
// field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
function f(a: A, w: any): void { a.x = w; }
const g: any = f;
const b = new B();
g(b, v);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
