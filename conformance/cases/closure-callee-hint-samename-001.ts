// A call through a local arrow types its closure argument by that
// arrow's own parameters, not by a function declaration of the same
// name, and two arrows of one name in two functions keep their own.
type F = (x: number) => number;
function h(x: number): number { return x / 2; }
function op(a: F, n: number) { return a(n); }
function user() { const op = (n: number, f: F) => f(n); return op(1, (x) => x + 1); }
function a1() { const run = (f: F, n: number) => f(n); return run((x) => x * 3, 5); }
function a2() { const run = (n: number, f: F) => f(n); return run(7, (x) => x - 1); }
console.log(user(), op(h, 4));
console.log(a1(), a2());
