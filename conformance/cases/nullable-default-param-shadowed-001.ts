// A default reading a name that the body declares again reads the
// binding around the function (§10.2.11 evaluates it in the parameter
// scope), also for an `undefined` that only arrives at runtime.
let base = 3;
function mk(): (() => number) | undefined {
  return undefined;
}
function h(x: (() => number) | undefined = () => base): number {
  let base = 4;
  return x === undefined ? -1 : x() + base;
}
console.log(h(), h(undefined), h(() => 10), h(mk()));
