// No local binding of the name: the call reaches the top-level
// function. Shape: sibling-shadow.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function other(fs: Op[]) { const op = fs[0]; return op(1, (x) => x + 1); }
function user() { return op(1, (x: any) => x + 1); }
console.log(user(), other([(n: number, f: F) => f(n)]), op(2, (s) => s + 1));
