// as 022, the crossing made by a call passing the instance to a
// parameter of the expected class's type
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
class P { m(a: A, w: any): void {} }
class Q { m(a: B, w: any): void { a.x = w; } }
function run(p: P, a: A) { p.m(a, v); }
const a = new A();
run(new Q(), a);
let t = 0;
for (let k = 0; k < 3; k++) t += a.x;
console.log(t, typeof a.x);
