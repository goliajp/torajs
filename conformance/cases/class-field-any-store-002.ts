// writes through an interface, the any lane, Reflect.set and after a
// delete, each read back through the class type
interface HasX { x: number }
class A { x: number = 1; }
class B { x: number = 2; }
const v: any = JSON.parse('"str"');

const a1 = new A();
const i1: HasX = a1;
i1.x = v;
console.log(a1.x, typeof a1.x);

const b1 = new B();
(b1 as any).x = v;
console.log(b1.x, typeof b1.x);

const b2 = new B();
Reflect.set(b2, "x", true);
console.log(b2.x, typeof b2.x);

const a2 = new A();
delete (a2 as any).x;
console.log(a2.x);
a2.x = v;
console.log(a2.x, typeof a2.x);

const b3 = new B();
console.log(b3.x + 1);
