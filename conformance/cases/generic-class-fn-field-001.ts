// A generic class whose field holds a function over its type parameter,
// assigned in the constructor and called through `this`.
class Box<T> {
  f: (x: T) => void;
  constructor(f: (x: T) => void) {
    this.f = f;
  }
  run(v: T): void {
    this.f(v);
    this.f(v);
  }
}
const b = new Box<number>((x) => {
  console.log(x * 2);
});
b.run(21);
const s = new Box<string>((x) => {
  console.log(x.toUpperCase(), x.length);
});
s.run("ab");

class Mapper<T, U> {
  g: (x: T) => U;
  constructor(g: (x: T) => U) {
    this.g = g;
  }
  apply(v: T): U {
    return this.g(v);
  }
  both(a: T, b: T): U[] {
    return [this.g(a), this.g(b)];
  }
}
const m = new Mapper<number, string>((x) => {
  return "#" + x;
});
console.log(m.apply(5));
const pair = m.both(1, 2);
console.log(pair.length, pair[0], pair[1]);
const lens = new Mapper<string, number[]>((x) => {
  return [x.length, x.length * 2];
});
const r = lens.apply("abc");
console.log(r[0] + r[1]);

// nested: a generic function builds the generic class from its own
// type parameter
function wrap<T>(v: T, f: (x: T) => void): void {
  const inner = new Box<T>(f);
  inner.run(v);
}
wrap(3, (x) => {
  console.log("wrapped", x + 1);
});
wrap("w", (x) => {
  console.log("wrapped", x + "!");
});
