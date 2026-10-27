// A typed default that reads an earlier parameter, and a body `var` of
// the defaulted parameter's name: the `var` redeclares the parameter
// and starts from its value (§10.2.11 step 28); a closure made in the
// parameter list keeps the parameter.
function h(k: number, x: number = k + 1): number {
  var x;
  return x;
}
console.log(h(1), h(1, 5));
function h2(k: number, x: number = k + 1, f: () => number = () => x): number {
  var x = 9;
  return x * 100 + f();
}
console.log(h2(1), h2(1, 5));
const ar = (k: number, x: number = k * 2): number => {
  var x;
  return x + 1;
};
console.log(ar(3), ar(3, 1));
