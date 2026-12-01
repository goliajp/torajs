// A const alias of a parameter that shares a top-level function's
// name holds the parameter's value: the call through it runs the
// function passed in, never the declaration of that name.
type P = { a: number };
type Op = (p: P) => number;
function op(p: P) { return p.a * 100; }
function other(p: P) { return p.a + 1; }
function user(op: Op, v: any) { const q = op; return q(v); }
console.log(user(other, { a: 1 }));
