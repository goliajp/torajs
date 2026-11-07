// A binding annotated with a function type holds a function expression
// reading `this`; `.call` / `.apply` hand it the explicit receiver.
class E {
  n = 1;
  m = 2;
}
const e = new E();

type G = (this: E) => number;
const g: G = function (this: E) {
  return this.n + 10;
};
console.log(g.call(new E()));

type H = (this: E, k: number) => number;
const h: H = function (this: E, k: number) {
  return this.n * k + this.m;
};
console.log(h.call(e, 7));
console.log(h.apply(e, [3]));

// a rest-tail annotation takes the boxed entry, receiver included
type L = (this: E, ...args: any[]) => void;
const l: L = function (this: E, x: number) {
  console.log(this.n, x);
};
l.call(e, 5);
l.apply(e, [6]);

// a body that never reads `this` ignores the receiver
const p: (x: number) => number = function (x: number) {
  return x * 2;
};
console.log(p.call(e, 21), p(4));

function app(f: (this: E, s: string) => string, s: string): string {
  return f.call(e, s) + f.apply(e, [s]);
}
console.log(app(function (this: E, s: string) { return s + this.m; }, "w"));
