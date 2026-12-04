// a named function stored with with() into the product of a function-typed array
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1, (n) => n + 3];
const ys = xs.with(0, dbl);
console.log(ys.length, ys.map((g) => g(5)).join(","));
