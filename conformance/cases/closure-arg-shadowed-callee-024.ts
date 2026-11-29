// No local binding of the name: the call reaches the top-level
// function. Shape: after-block.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user(fs: Op[]) { let r = 0; { const op = fs[0]; r = op(1, (x) => x + 1); } return r + op(1, (x: any) => x + 1); }
console.log(user([(n: number, f: F) => f(n)]), op(2, (s) => s + 1));
