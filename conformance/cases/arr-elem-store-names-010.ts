// a named function stored with fill into a function-typed array
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1, (n) => n + 3];
xs.fill(dbl, 1);
console.log(xs.length, xs.map((g) => g(5)).join(","));
