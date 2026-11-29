// A local binding named like a top-level function inside a generic
// function: every instance calls the local value. Shape: generic.
type F = (x: number) => number;
type Op = (n: number, f: F) => number;
function op(n: number, a: (s: number) => number) { return a(n) * 100; }
function user<T>(fs: Op[], t: T) { const op = fs[0]; const g = () => op(1, (x: any) => x + 1); console.log(t); return g(); }
console.log(user([(n: number, f: F) => f(n)], 5), user([(n: number, f: F) => f(n)], "s"), op(2, (s) => s + 1));
