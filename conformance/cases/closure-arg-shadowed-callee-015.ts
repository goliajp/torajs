// A local binding named like a top-level function is what a call
// through that name reaches; the top-level declaration's signature
// does not decide the call. Shape: method-param.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
class K { run(op: Op) { return op(1, (x: any) => x + 1); } }
console.log(new K().run((n: number, f: F) => f(n)), op(2, (s) => s + 1));
