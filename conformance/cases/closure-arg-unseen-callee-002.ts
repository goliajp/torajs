// A function argument of another face handed to a closure stored in a
// field: assigned in the constructor, inherited from a base class, or
// an optional field called through `?.`.
class K {
  g: (n: number, f: (x: number) => number) => number;
  constructor() {
    this.g = (n, f) => f(n);
  }
}
const k = new K();
console.log(k.g(1, (x) => x + 1));

class C extends K {
  h = 3;
}
const c = new C();
console.log(c.g(2, (x) => x + 1), c.h);

type O = { g?: (n: number, f: (x: number) => number) => number };
function mk(): O {
  return { g: (n, f) => f(n) };
}
console.log(mk().g?.(3, (x) => x + 1));

const d: { [k: string]: (n: number, f: (x: number) => number) => number } = {};
d.run = (n, f) => f(n);
console.log(d.run(4, (x) => x * 2));
