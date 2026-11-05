// a type parameter that a default names is spelled anew inside the
// body; the new spelling must not take over an outer type parameter the
// body reads under that name
interface Item {
  n: number;
}
class Box<T = Item> {
  v!: T;
}

class Outer<Item__tparam1> {
  a: Item__tparam1;
  constructor(a: Item__tparam1) {
    this.a = a;
  }
  g<Item>(tag: Item): Item__tparam1 {
    const b: Box = new Box();
    b.v = { n: 3 };
    const t: Item = tag;
    console.log(b.v.n, t);
    return this.a;
  }
}
console.log(new Outer(7).g("tag") + 1);
console.log(new Outer("s").g(true).length);
