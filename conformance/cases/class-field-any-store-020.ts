// a subclass method taking a class's instance where the base method
// takes any value, called through the base type with another class's
// instance, writes an any value into that instance's field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { m(a: any, w: any): void {} }
class Q extends P { m(a: B, w: any): void { a.x = w; } }
const p: P = new Q();
const a = new A();
p.m(a, v);
let t = 0;
for (let i = 0; i < 3; i++) t += a.x;
console.log(t, typeof a.x);
