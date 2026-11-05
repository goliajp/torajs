// a callback typed to take one class's instance, run over an array of
// another class's instances, writes an any value into their field
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"s"');
const b = new B();
const bs: B[] = [b];
bs.forEach((a: A) => { a.x = v; });
let t = 0;
for (let i = 0; i < 3; i++) t += b.x;
console.log(t, typeof b.x);
