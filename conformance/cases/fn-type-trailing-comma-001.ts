// a function type's parameter list may end with a comma
type F = (
  a: string,
  b: number,
) => string;
const f: F = (a, b) => a + ":" + b;
console.log(f("x", 1));

type G = (n: number,) => number;
const g: G = (n) => n * 2;
console.log(g(21));

const hs: ((s: string,) => number)[] = [(s) => s.length];
console.log(hs[0]("four"));

function call(cb: (x: number, y: number,) => number): number {
  return cb(3, 4);
}
console.log(call((x, y) => x * y));
