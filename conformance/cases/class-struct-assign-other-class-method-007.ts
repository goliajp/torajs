// An instance of another class stored as a Map value of a class type
// runs the body of the class it was made from.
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
const m = new Map<string, N>();
m.set("a", new P());
console.log("map", m.get("a")!.sum());
