// Iterable objects spread into any[] literals: a generator's class
// instances (fresh and held in a binding), numbers between literal
// elements, a class with its own iterator, and a spread in a loop.
class P {
  constructor(public n: number) {}
}
function* gen(): Generator<P> {
  yield new P(1);
  yield new P(2);
}
function* nums() {
  yield 1;
  yield 2;
  yield 3;
}
const xs: any[] = [...gen()];
console.log(xs.length, xs[0].n + xs[1].n, xs[1] instanceof P);
const g = gen();
const ys: any[] = [...g];
console.log(ys.length, ys[0].n);
const zs: any[] = [0, ...nums(), 4];
console.log(zs.join(","));
class Bag {
  *[Symbol.iterator]() {
    yield "a";
    yield "b";
  }
}
const bs: any[] = [...new Bag()];
console.log(bs.join("-"));
for (let i = 0; i < 3; i++) {
  const t: any[] = [...gen()];
  console.log(t[i % 2].n);
}
