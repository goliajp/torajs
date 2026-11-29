// A local binding named like a top-level function is what a call
// through that name reaches; the top-level declaration's signature
// does not decide the call. Shape: letmut.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user(fs: Op[]) { let op = fs[0]; op = fs[1]; return op(1, (x: any) => x + 1); }
console.log(user([(n: number, f: F) => f(n), (n: number, f: F) => f(n) + 10]), op(2, (s) => s + 1));
