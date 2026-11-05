// any values handed to a callback whose parameter is a class type
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
const xs: any[] = JSON.parse('[{"x": 5}]');
xs.forEach((a: A) => { console.log(a.x, a instanceof A); });
const ys: any[] = [new B()];
ys.forEach((a: A) => { console.log(a.x, a instanceof A); });
const a = new A();
(a as any).x = v;
function run(zs: any[], f: (p: A) => void) { zs.forEach(f); }
run([a], (p: A) => { console.log(p.x, typeof p.x); });
const b = new B();
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t);
