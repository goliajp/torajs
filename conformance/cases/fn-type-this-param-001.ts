// A TS this-parameter in a function type types `this` and adds no parameter.
class E {
  n = 1;
}
type L = (this: E, ...args: any[]) => void;
const fs: L[] = [
  function (this: E, x: number) {
    console.log(this.n, x);
  },
];
const args: any[] = [5];
const e = new E();
for (const l of fs) l.call(e, ...args);

type G = (this: E) => number;
const g: G = function (this: E) {
  return this.n + 10;
};
console.log(g.call(e));

type H = (this: E, k: number,) => number;
const h: H = function (this: E, k: number) {
  return this.n * k;
};
console.log(h.call(e, 7));

function apply(f: (this: E, s: string) => string, s: string): string {
  return f.call(e, s);
}
console.log(apply(function (this: E, s: string) { return s + this.n; }, "v"));
