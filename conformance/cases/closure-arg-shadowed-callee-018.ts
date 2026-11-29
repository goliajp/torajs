// A local binding named like a top-level function is what a call
// through that name reaches. Shape: catch.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user(f: Op) { try { throw f; } catch (op: any) { return op(1, (x: any) => x + 1); } }
console.log(user((n: number, f: F) => f(n)), op(2, (s) => s + 1));
