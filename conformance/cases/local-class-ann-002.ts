// a type read from an outer binding, a nested shadow, and an annotation before the declaration
class A { k = "top"; }
const t: A = new A();
function f(): string {
  let early: A | null = null;
  class A { k = "f"; }
  early = new A();
  const y: typeof t = t;
  function g(): string {
    class A { k = "g"; }
    const z: A = new A();
    return z.k;
  }
  {
    class A { k = "blk"; }
    const b: A = new A();
    return early.k + y.k + g() + b.k;
  }
}
console.log(f());
