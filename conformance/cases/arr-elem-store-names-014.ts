// an immutable binding of a named function kept by concat() in the product
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1];
const h: F = dbl;
const ys = xs.concat(h);
console.log(ys.length, ys.map((g) => g(5)).join(","));
