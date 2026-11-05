// A default reading a name that the body declares again is evaluated
// where the parameters are, so it stays with the call site; the body
// keeps `undefined` in the parameter's type and tests it.
let base = 3;
function h(x: (() => number) | undefined = () => base): number {
  let base = 4;
  return x === undefined ? -1 : x() + base;
}
console.log(h(), h(undefined), h(() => 10));
