// A local bound to a call's result is called with the signature that
// call's declaration returns, not with a function declaration of the
// same name elsewhere.
type F = (x: number) => number;
function op(n: number, a: (s: string) => string) { return a("v" + n); }
function pick(): (n: number, f: F) => number { return (n, f) => f(n); }
function user() {
  const op = pick();
  return op(1, (x) => x + 1);
}
console.log(user(), op(2, (s) => s + "!"));
