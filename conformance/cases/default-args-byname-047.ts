// a function called as a constructor, directly and through a derived class
const tag = "t";
function F(this: any, g = () => tag) {
  this.v = g();
}
console.log(new (F as any)().v);
class D extends (F as any) {}
console.log((new D() as any).v);
