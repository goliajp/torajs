// A local binding named like a top-level function is what a call
// through that name reaches. Shape: innerfn.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user() { function op(n: number, f: F) { return f(n); } return op(1, (x: any) => x + 1); }
console.log(user(), op(2, (s) => s + 1));
