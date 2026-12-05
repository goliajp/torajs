// a named function kept by concat() in the product of a function-typed array
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1];
const ys = xs.concat(dbl);
console.log(ys.length, ys.map((g) => g(5)).join(","));
