// a function-typed parameter kept by concat() in the product of a function-typed array
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
function put(xs: F[], f: F): F[] {
  return xs.concat(f);
}
const xs: F[] = [(n) => n + 1];
const ys = put(xs, dbl);
console.log(ys.length, ys.map((g) => g(5)).join(","));
