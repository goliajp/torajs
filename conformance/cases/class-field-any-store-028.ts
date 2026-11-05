// a function taking one class's instance, handed through an any
// parameter and called there with another class's instance, writes an
// any value into its field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
function f(a: A, w: any): void { a.x = w; }
function call(g: any, x: any, w: any) { g(x, w); }
const b = new B();
call(f, b, v);
let t = 0;
for (let k = 0; k < 3; k++) t += b.x;
console.log(t, typeof b.x);
