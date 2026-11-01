// An instance of another class held through an interface and assigned
// to a class type runs the body of the class it was made from.
class N {
  x = 1;
  sum(): number {
    return this.x + 100;
  }
}
class P {
  x = 2;
  sum(): number {
    return this.x + 5;
  }
}
console.log("own", new N().sum());
interface I {
  x: number;
  sum(): number;
}
const i: I = new P();
const n: N = i;
console.log("interface", n.sum());
