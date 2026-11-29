// A namespace static handed to a call reaches the parameters of the
// function the callee resolves to: a local binding or a parameter that
// shares a top-level function's name is not that function, so the value
// it receives is still `Math.sin` itself.
type F = (x: number) => number;
function apply(f: F, x: number): number { return f(x); }
const k = 3;

function arrow() {
  const apply = (f: unknown, x: number) => f === Math.sin;
  return apply(Math.sin, 1);
}
function named() {
  const apply = (f: any, x: number) => f.name + ":" + x;
  return apply(Math.abs, 1);
}
function param(apply: (f: unknown, x: number) => boolean) {
  return apply(Math.sin, 1);
}
function typedLocal() {
  const run = (f: F, x: number) => f(x);
  return run((x: number) => x + k, 1) + " " + run(Math.abs, -4);
}
console.log(apply((x) => x + k, 1), apply(Math.abs, -2));
console.log(arrow(), named(), param((f, x) => f === Math.sin));
console.log(typedLocal());
