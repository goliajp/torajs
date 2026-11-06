// §10.2.11: every parameter lives in one parameter environment, so a
// closure in a default captures a LATER parameter, not a same-named
// variable of the caller. An arrow called inside the default runs while
// that later parameter is still uninitialized: ReferenceError.

var b = 100;
console.log(((f = () => b, b = 7) => f())());
function g(f = () => b, b = 8) {
  return f();
}
console.log(g());
console.log(g(undefined, 9));
function g2(f = () => b, b) {
  b = 3;
  return f();
}
console.log(g2(undefined, 4));
function g3(f = () => b, b = 1) {
  return [f(), b].join(",");
}
console.log(g3(undefined, 2));
function g7(f = () => b, b = 7) {
  return f;
}
console.log(g7()());
function outer(k: number) {
  function inner(f = () => b + k, b = 1) {
    return f();
  }
  return inner();
}
console.log(outer(5));
const g4 = (a = ((b) => b)(5), b = 9) => [a, b].join(",");
console.log(g4());
const g6 = (a = (() => { let b = 2; return b; })(), b = 9) => a;
console.log(g6());
try {
  ((a = ((x = b) => x)(), b) => a)();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof ReferenceError);
}
function h(a = ((x = b) => x)(), b) {
  return a;
}
try {
  h();
  console.log("no throw");
} catch (e) {
  console.log(e instanceof ReferenceError);
}
console.log(h(5));
