// A local binding named like a top-level function is what a call
// through that name reaches; the top-level declaration's signature
// does not decide the call. Shape: destr-obj.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user(o: { op: Op }) { const { op } = o; return op(1, (x: any) => x + 1); }
console.log(user({ op: (n: number, f: F) => f(n) }), op(2, (s) => s + 1));
