// a private method called on a class-typed receiver the lowering holds
// in an any (a map's value cast back to its class), in a program that
// also assigns one class's instance into another class's binding
class A { v = 1; f(): number { return 1; } }
class B { w = 0; v = 2; f(): number { return 2; } }
const ab: A = new B();
console.log(ab.f());

class N {
  x = 1;
  #p(): number { return this.x + 100; }
  pub(): number { return this.x + 10; }
  static run(m: Map<string, N>): number { return (m.get("a") as N).#p(); }
  static pubRun(m: Map<string, N>): number { return (m.get("a") as N).pub(); }
}
const m = new Map<string, N>();
m.set("a", new N());
console.log(N.run(m), N.pubRun(m));
