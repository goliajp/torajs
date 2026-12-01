// A const alias of a local that shares a top-level function's name
// holds the local's value: an `any` argument for its object
// parameter goes through that value's boxed entry.
type P = { a: number };
type Op = (p: P) => number;
function op(p: P) { return p.a * 100; }
const impl: Op = (p: P) => p.a + 1;
function user(fs: Op[], v: any) { const op = fs[0]; const q = op; return q(v); }
console.log(user([impl], { a: 1 }));
