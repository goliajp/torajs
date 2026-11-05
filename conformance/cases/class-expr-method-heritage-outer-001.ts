// a class written in a named class expression's method body reads the
// outer names its heritage spells: the enclosing class scope binds only
// its own name (§15.7.14 step 3), and a class with no name of its own
// binds nothing
class Outer {
  n: number = 5;
}
class K {
  tag: string = "outer";
}
const m = class M {
  make(): number {
    const C = class extends Outer {};
    class D extends Outer {}
    return new C().n + new D().n;
  }
  kind(): string {
    const E = class extends K {};
    return new E().tag;
  }
};
const o = new m();
console.log("method " + o.make() + " " + o.kind() + " " + new K().tag);
