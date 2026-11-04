// a class whose method takes another class's instance stands where a
// class whose same method takes its own is expected, and is handed one
// of those, whose field it writes an any value into
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { m(a: A, w: any): void {} }
class Q { m(a: B, w: any): void { a.x = w; } }
const p: P = new Q();
const a = new A();
p.m(a, v);
let t = 0;
for (let k = 0; k < 3; k++) t += a.x;
console.log(t, typeof a.x);
