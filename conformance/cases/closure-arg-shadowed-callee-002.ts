// A for-of head binding named like a top-level function is what the
// call in the loop body reaches.
function op(n: number, a: (s: number) => number) { return a(n); }
function user(fs: ((f: (x: number) => number) => number)[]) { const op = fs[0]; return op((x: any) => x); }
console.log(user([(f: (x: number) => number) => f(1)]));
