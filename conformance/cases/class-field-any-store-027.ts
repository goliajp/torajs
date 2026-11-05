// as 022, the class standing in declaring the method as an arrow
// function field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { m(a: A, w: any): void {} }
class Q { m = (a: B, w: any): void => { a.x = w; }; }
const p: P = new Q();
const a = new A();
p.m(a, v);
let t = 0;
for (let k = 0; k < 3; k++) t += a.x;
console.log(t, typeof a.x);
