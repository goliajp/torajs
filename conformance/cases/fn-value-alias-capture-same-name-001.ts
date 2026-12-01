// The same alias, called from a closure that captures it.
type P = { a: number };
type Op = (p: P) => number;
function op(p: P) { return p.a * 100; }
const impl: Op = (p: P) => p.a + 1;
function user(fs: Op[], v: any) { const op = fs[0]; const q = op; const g = () => q(v); return g(); }
console.log(user([impl], { a: 1 }));
