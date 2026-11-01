// A read, a write and an iteration through a class type reach the
// accessor or the iterator of the class the instance was made from: a
// getter or a setter both classes declare, a getter the other class
// answers with a field, and a `[Symbol.iterator]` both declare, read by
// for-of, spread, destructuring and Array.from.
class N {
  x = 1;
  get total(): number {
    return this.x + 100;
  }
  set bump(a: number) {
    this.x = a + 100;
  }
}
class P {
  x = 2;
  get total(): number {
    return this.x + 5;
  }
  set bump(a: number) {
    this.x = a + 5;
  }
}
const ns: N[] = [new N(), new P()];
for (const n of ns) {
  const before = n.total;
  n.bump = 1;
  console.log(before, n.x, n.total);
}

class T {
  x = 1;
  get total(): number {
    return this.x + 100;
  }
}
class U {
  x = 1;
  total = 7;
}
const t: T = new U();
console.log(t.total + 1);

class G {
  x = 1;
  *[Symbol.iterator](): Generator<number> {
    yield 1;
    yield 10;
  }
}
class H {
  x = 1;
  *[Symbol.iterator](): Generator<number> {
    yield 2;
    yield 20;
  }
}
const g: G = new H();
console.log([...g].join(","));
const [a, b] = g;
console.log(a, b, Array.from(g).length);
let sum = 0;
for (const v of g) sum += v;
console.log(sum);
const gs: G[] = [new G(), new H()];
for (const it of gs) for (const v of it) console.log(v * 2);
