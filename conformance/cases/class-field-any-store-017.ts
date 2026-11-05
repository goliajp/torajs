// a function taking a class instance, held where a function taking any
// is expected, called with another class's instance
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
const b = new B();
const f: (p: any) => void = (a: A) => { a.x = v; };
f(b);
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
