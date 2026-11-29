// No local binding of the name: the call reaches the top-level
// function. Shape: direct.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user() { return op(1, (x: any) => x + 1); }
console.log(user(), op(2, (s) => s + 1));
