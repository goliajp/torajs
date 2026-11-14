// A generator's class instances spread into an any[] literal.
class P {
  constructor(public n: number) {}
}
function* gen(): Generator<P> {
  yield new P(1);
  yield new P(2);
}
const xs: any[] = [...gen()];
console.log(xs.length, xs[0].n + xs[1].n, xs[1] instanceof P);
