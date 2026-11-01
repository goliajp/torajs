// A value of an interface that more than one class fills, asserted to
// be an instance of one of them, reads that class's fields and runs
// its methods, bound or through the cast itself.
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
interface I {
  x: number;
  sum(): number;
}
const i: I = new N();
const j: I = new P();
console.log("through I", i.sum(), j.sum());
const k = i as N;
console.log("bound", k.x, k.sum());
console.log("cast", (i as N).x, (i as N).sum());
