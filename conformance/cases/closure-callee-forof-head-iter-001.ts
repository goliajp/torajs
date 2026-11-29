// A `for … of` head over an instance of an iterable class, or over a
// generator, takes the element type the iterator's methods write.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
class It {
  i = 0;
  constructor(public xs: Op[]) {}
  next(): { value: Op; done: boolean } {
    const d = this.i >= this.xs.length;
    const v = this.xs[d ? 0 : this.i];
    this.i++;
    return { value: v, done: d };
  }
}
class Bag {
  constructor(public xs: Op[]) {}
  [Symbol.iterator](): It { return new It(this.xs); }
}
function* gen(): Generator<Op> {
  yield (n: number, f: F) => f(n);
  yield (n: number, f: F) => f(n) * 10;
}
function fromClass() {
  let r = 0;
  for (const op of new Bag([(n: number, f: F) => f(n), (n: number, f: F) => f(n) * 10])) {
    r += op(1, (x) => x + 1);
  }
  return r;
}
function fromGenerator() {
  let r = 0;
  for (const op of gen()) { r += op(1, (x) => x + 1); }
  return r;
}
console.log(fromClass(), fromGenerator());
