// a function-typed parameter stored with splice, then called from the array:
// a named function and a closure both reach the parameter
type F = (n: number) => number;
function keep(xs: F[], f: F) {
  xs.splice(0, 0, f);
}
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1];
keep(xs, dbl);
const k = 3;
keep(xs, (n) => n * k);
console.log(xs.length, xs.map((g) => g(5)).join(","));
function swap(ys: F[], f: F) {
  ys.splice(1, 1, f, f);
}
swap(xs, dbl);
console.log(xs.length, xs.map((g) => g(7)).join(","));
