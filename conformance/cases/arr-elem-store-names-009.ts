// a named function stored with splice into a function-typed array
type F = (n: number) => number;
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1];
xs.splice(0, 0, dbl);
console.log(xs.length, xs.map((g) => g(5)).join(","));
