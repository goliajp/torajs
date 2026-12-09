// a function-typed parameter stored with fill, directly and from a closure
// that captures it, then called from the array
type F = (n: number) => number;
function fillWith(xs: F[], f: F) {
  xs.fill(f, 1);
}
function inc(n: number) {
  return n + 1;
}
const xs: F[] = [(n) => n, (n) => n, (n) => n];
fillWith(xs, inc);
console.log(xs.map((g) => g(10)).join(","));
function later(xs: F[], f: F) {
  return () => xs.fill(f);
}
const off = 100;
later(xs, (n) => n + off)();
console.log(xs.map((g) => g(1)).join(","));
