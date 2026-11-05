// a default means what it names where the class is declared: inside a
// generic body, a word of the default that the body's own type
// parameter spells is still the class's parameter or the outer type
type Item = { n: number };

class Pair<T, U = T> {
  a: T;
  b!: U;
  constructor(a: T) {
    this.a = a;
  }
}

function mk<T>(n: number, tag: T) {
  const p = new Pair(n);
  p.b = n + 1;
  return [p.a + p.b, tag] as const;
}
console.log(mk<string>(1, "s")[0], mk<boolean>(2, true)[0]);

class Box<T = Item> {
  v!: T;
}

function g<Item>(x: Item): number {
  const b = new Box();
  b.v = { n: 3 };
  return b.v.n + (typeof x === "string" ? x.length : 0);
}
console.log(g<string>("ab"));

class Duo<A, B = Item> {
  a: A;
  b!: B;
  constructor(a: A) {
    this.a = a;
  }
}

function h<Item>(x: Item): number {
  const d = new Duo<number>(4);
  d.b = { n: 5 };
  return d.a + d.b.n + (x ? 1 : 0);
}
console.log(h<boolean>(true));

function k<X>(x: X) {
  class C<T = X> {
    v!: T;
  }
  const c = new C();
  c.v = x;
  return c.v;
}
console.log(k<string>("kk").length, k<number>(7) + 1);
