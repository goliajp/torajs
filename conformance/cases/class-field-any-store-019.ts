// a subclass method taking another class's instance where the base
// method takes its own, called through the base type, writes an any
// value into the field of the instance the base type's argument holds
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { m(a: A, w: any): void {} }
class Q extends P { m(a: B, w: any): void { a.x = w; } }
const p: P = new Q();
const a = new A();
p.m(a, v);
let t = 0;
for (let i = 0; i < 3; i++) t += a.x;
console.log(t, typeof a.x);
