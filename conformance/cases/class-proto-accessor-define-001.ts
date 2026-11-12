// A class getter and setter replaced on the prototype through
// Object.defineProperty is what the typed and the any read and write
// find (§10.1.8.1 [[Get]], §10.1.9.1 [[Set]] walk the prototype).
class C {
  v = 0;
  get x(): number {
    return 1;
  }
  set x(n: number) {
    this.v = n;
  }
}
const c = new C();
console.log(c.x, (c as any).x);
c.x = 3;
console.log(c.v);
Object.defineProperty(C.prototype, "x", {
  configurable: true,
  get(this: C) {
    return 2 + this.v;
  },
  set(this: C, n: number) {
    this.v = n * 10;
  },
});
console.log(c.x, (c as any).x);
c.x = 5;
console.log(c.v, c.x);
(c as any).x = 6;
console.log(c.v, (c as any).x);
