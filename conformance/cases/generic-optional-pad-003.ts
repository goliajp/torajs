// A generic function whose optional parameter's annotation names the
// type variable only as a property key: omitting it still binds T from
// the other argument.
function f<T>(x: T, y?: { T: number }) {
  return x + " " + (y === undefined ? "none" : y.T);
}
function g<T>(x: T, y?: { T: T }) {
  return x + " " + (y === undefined ? "none" : y.T);
}
console.log(f(1));
console.log(f("a"));
console.log(f(2, { T: 3 }));
console.log(g(1));
console.log(g("b", { T: "c" }));
