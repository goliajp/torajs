// A call runs the function its callee names where the call sits: an
// arrow a local binds under the name of a top-level function, a
// parameter of that name, and two arrows of one name in two functions
// each keep their own parameter list.
type F = (x: number) => number;
function h(x: number): number { return x / 2; }
function g(x: number): number { return x * 10; }

function op(a: F, n: number) { return a(n); }
function local() { const op = (n: number, f: F) => f(n); return op(1, (x: number) => x + 1); }
function byParam(op: (n: number, f: F) => number) { return op(3, (x) => x + 1); }
console.log(local(), op(h, 4), byParam((n, f) => f(n)), op((x) => x - 1, 4));

function a() { const inner = (f: F, n: number) => f(n); return inner(g, 2); }
function b() { const inner = (n: number, f: F) => f(n); return inner(4, h); }
console.log(a(), b());

function mk(): F { return g; }
function use(f: F) { return f(1); }
function user() { const mk = () => (x: number) => x + 1; const f = mk(); return use(f); }
console.log(user(), use(mk()));
