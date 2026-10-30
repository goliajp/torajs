// An expression-bodied arrow handed to a `=> void` parameter of a
// generic: the callee discards whatever the arrow returns, so any
// return type is assignable to void (TS) and nothing binds from it.
class Box<T> {
  v: T;
  constructor(v: T) { this.v = v; }
  each(f: (x: T) => void): void { f(this.v); }
}
function run<T>(v: T, f: (x: T) => void): void { f(v); }
function forAll<T>(xs: T[], f: (x: T) => void): void {
  for (let i = 0; i < xs.length; i++) f(xs[i]);
}

const b = new Box<number>(1.5);
b.each((x) => console.log(x * 3));
b.each((x) => [x, x]);
b.each((x) => "s" + x);
const s = new Box<string>("ab");
s.each((x) => console.log(x.length));
s.each((x) => x + "!");

run(3, (x) => [x]);
run("a", (x) => "s" + x);
run(4, (x) => console.log(x));
run(5, (x) => x * 2);

let total = 0;
forAll([1, 2, 3], (x) => (total = total + x));
console.log(total);
forAll(["p", "q"], (x) => console.log(x + x));
forAll([1, 2], (x) => [x, x + 1]);
console.log("done");
