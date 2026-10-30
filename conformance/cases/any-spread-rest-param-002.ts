// An `any` spread into a typed rest parameter inside a body the
// compiler clones: a generic function's specialization, and a function
// whose array parameter received an `any[]`. The clone spreads with the
// same §13.3.8.1 GetIterator walk, so a source with no iterator throws
// there too, and the rest elements bind as yielded.
function r(...xs: number[]): number {
  let s = 0;
  for (const x of xs) s += x;
  return s;
}
function rec(...xs: number[]): number {
  return xs.length === 0 ? 0 : xs[0] + rec(...xs.slice(1));
}
const m: any = ["a", 1];
console.log(rec(...m));
const m3: any = ["a", "b", 1];
console.log(rec(...m3));

function g<T>(t: T, v: any): number {
  return r(...v);
}
console.log(g(1, [1, 2]));
console.log(g("s", ["a", 2]));
try {
  g(1, 5);
} catch (e) {
  console.log("g caught", e instanceof TypeError);
}

function h(a: number[], v: any): number {
  return a.length + r(...v);
}
const aa: any = [1, 2];
console.log(h(aa, [3, 4]));
try {
  h(aa, 7);
} catch (e) {
  console.log("h caught", e instanceof TypeError);
}
const al: any = { length: 2, 0: 1, 1: 2 };
try {
  h(aa, al);
} catch (e) {
  console.log("h array-like caught", e instanceof TypeError);
}

// typed operations on the rest array of a clone, with an element of
// another kind and with numbers
function f1(...xs: number[]) {
  return xs[0] + 1;
}
function f3(...xs: number[]) {
  return xs.map((x) => x * 2).join(",");
}
function sum(ys: number[]) {
  let s = 0;
  for (const y of ys) s += y;
  return s;
}
function f4(...xs: number[]) {
  return sum(xs);
}
class C {
  k = 10;
  m(...xs: number[]) {
    return this.k + xs[0];
  }
}
const v: any = ["a", 1];
const w: any = [2, 3];
console.log(f1(...v), f1(...w));
console.log(f3(...v), f3(...w));
console.log(f4(...v), f4(...w));
const c = new C();
console.log(c.m(...v), c.m(...w));
console.log(f1(5), f3(1), f4(1, 2), c.m(1));
