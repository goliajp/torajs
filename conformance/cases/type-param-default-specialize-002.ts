// a default written into a generic body means what it names where the
// class is declared, even when the body's own type parameter is
// spelled the same
interface Item {
  n: number;
}

class Box<T = Item> {
  constructor(public v: T) {}
}

function g<Item>(tag: Item): number {
  const b: Box = new Box({ n: 1 });
  return b.v.n + (typeof tag === "string" ? tag.length : 0);
}
console.log(g("s"), g<string>("abc"));

class P<T = Item> {
  v!: T;
}

function f<Item>(x: Item) {
  class D extends P {}
  const d = new D();
  d.v = { n: 1 };
  return [d.v.n, x] as const;
}
console.log(f("w")[0], f("w")[1], f(7)[1]);

class Pair<A, B = Item> {
  a: A;
  b!: B;
  constructor(a: A) {
    this.a = a;
  }
}

function h<Item>(x: Item): number {
  const p = new Pair<Item>(x);
  p.b = { n: 5 };
  const q: Pair<number> = new Pair(2);
  q.b = { n: 6 };
  return p.b.n + q.b.n + q.a;
}
console.log(h(true), h<string>("x"));
