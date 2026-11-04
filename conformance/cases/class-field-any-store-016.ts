// a callback typed to take a class instance, handed an any array
// holding another class's instance, writes an any value into its field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
const b = new B();
const ys: any[] = [b];
ys.forEach((a: A) => { a.x = v; });
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
