// A class field holding a generator object, the class itself held by
// another class's field (§15.7.10, §27.5).

function* down(n: number): Generator<number> {
  while (n > 0) yield n--;
}
class C1 {
  it = down(3);
}
class D1 {
  c = new C1();
}
console.log(new D1().c.it.next().value);

function* rec(n: number): Generator<number> {
  if (n > 0) {
    yield n;
    yield* rec(n - 1);
  }
}
class C2 {
  it = rec(3);
}
class D2 {
  c = new C2();
}
const d2 = new D2();
console.log([...d2.c.it].join(","));

class D3 {
  c: C1;
  constructor() {
    this.c = new C1();
  }
}
console.log(new D3().c.it.next().value);
