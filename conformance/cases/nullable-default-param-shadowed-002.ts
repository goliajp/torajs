// `T | null = d` and `T | null | undefined = d` whose default reads a
// name the body declares again: a runtime `undefined` binds the default,
// which reads the binding around the function, and `null` stays `null`.
let base = 3;
function mk(): (() => number) | undefined {
  return undefined;
}
function h(x: (() => number) | null = () => base): number {
  let base = 4;
  return x === null ? -1 : x() + base;
}
console.log(h(mk()), h(), h(null), h(() => 10));
function k(x: (() => number) | null | undefined = () => base): number {
  var base = 40;
  return x === null || x === undefined ? -1 : x() + base;
}
console.log(k(mk()), k(), k(undefined), k(null));
base = 5;
console.log(h(mk()), k(mk()));
