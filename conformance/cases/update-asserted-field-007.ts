// An update through an assertion steps a `string` field to a number
// (§13.4.2.1) wherever the field lives: a parent class's method stepping
// `this.s` on a subclass instance, read through the subclass, the parent
// class and a structural view; and a static field stepped on its
// constructor, read in place and from a function.
class C {
  s: string = "4";
  step(): void {
    (this.s as any)++;
  }
}
class K extends C {}
const k = new K();
k.step();
console.log(typeof k.s, k.s);
const asC: C = k;
const view: { s: string } = k;
console.log(typeof asC.s, asC.s, typeof view.s, view.s);
k.step();
console.log(k.s, JSON.stringify(k));

class Z {
  static s: string = "1";
  static b: boolean = false;
}
(Z.s as any)++;
console.log(typeof Z.s, Z.s);
--(Z.b as any);
function readZ(): string {
  return Z.s;
}
console.log(typeof readZ(), readZ(), typeof Z.b, Z.b);
