// a function taking a class instance, cast into an any array and called
// from there with another class's instance, writes an any value into its
// field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
function f(a: A, w: any): void { a.x = w; }
const b = new B();
const fs = [f] as any[];
fs[0](b, v);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
