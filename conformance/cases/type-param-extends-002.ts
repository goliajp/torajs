// `const` type parameters and variance annotations parse on every form
// that admits them and leave the runtime value alone
function first<const T extends readonly unknown[]>(xs: T): unknown {
  return xs[0];
}
console.log(first([7, 8, 9] as const));

class Tuple<const T extends readonly unknown[] = []> {
  constructor(public xs: T) {}
  size(): number {
    return this.xs.length;
  }
}
console.log(new Tuple([1, 2, 3] as const).size());

interface Producer<out T> {
  make(): T;
}
interface Consumer<in T> {
  take(x: T): void;
}
interface Both<in out T> {
  swap(x: T): T;
}
const pr: Producer<number> = { make: () => 5 };
const co: Consumer<number> = { take: (x) => console.log("took", x) };
const bo: Both<string> = { swap: (x) => x.toUpperCase() };
co.take(pr.make());
console.log(bo.swap("ab"));

type Fn<in A, out R = void> = (a: A) => R;
const f: Fn<number, string> = (a) => `n${a}`;
console.log(f(2));

class Box<in out T = number> {
  constructor(public v: T) {}
}
const bx: Box = new Box(6);
console.log(bx.v + 1);

// `out` and `in` as ordinary type parameter names
type Named<out> = { o: out };
const nm: Named<number> = { o: 1 };
console.log(nm.o);
