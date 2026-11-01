// An instance of another class held through an interface, cast to a
// class type and stored there, runs the body of the class it was made
// from.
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
const viaI: N = i as N;
console.log("interface", viaI.sum());
