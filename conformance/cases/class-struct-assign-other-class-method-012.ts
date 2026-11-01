// An instance of another class taken as an object destructuring
// default of a class type runs the body of the class it was made from.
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
const { e = new P() }: { e?: N } = {};
console.log("object default", e.sum());
