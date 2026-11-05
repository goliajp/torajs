// a default names what it names where it is declared: a body that
// declares its own class or type of that name does not capture it
class Inner {
  n = 1;
}
class Outer<T = Inner> {
  v!: T;
}
function f(): number {
  class Inner {
    s = "x";
  }
  const o: Outer = new Outer();
  o.v = { n: 5 };
  const i = new Inner();
  return o.v.n + i.s.length;
}
const top: Outer = new Outer();
top.v = new Inner();
console.log(top.v.n, f());

type Shape = { k: number };
class Holder<T = Shape> {
  v!: T;
}
function g(): number {
  type Shape = { s: string };
  const h: Holder = new Holder();
  h.v = { k: 7 };
  const own: Shape = { s: "ab" };
  return h.v.k + own.s.length;
}
console.log(g());

function k(): string {
  type Key = { name: string };
  class Named<T = Key> {
    v!: T;
  }
  const n = new Named();
  n.v = { name: "nm" };
  return n.v.name;
}
console.log(k());
