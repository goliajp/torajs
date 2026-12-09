// a function-typed parameter that only a named function reaches, stored
// with splice, then called from the array
type F = (n: number) => number;
function put(xs: F[], f: F) {
  xs.splice(0, 0, f);
}
function dbl(n: number) {
  return n * 2;
}
const xs: F[] = [(n) => n + 1];
put(xs, dbl);
console.log(xs.length, xs.map((g) => g(5)).join(","));
