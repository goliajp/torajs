// A closure argument handed to a call whose callee is not a name takes
// the parameter types the callee's written signature gives it: a call's
// returned arrow, a binding of one, an arm both branches agree on, an
// arrow called where it is written, a method's returned arrow.
type F = (x: number) => number;
function pick() { return (n: number, f: (x: number) => number) => f(n); }
function pickF(): (f: F) => number { return (f) => f(1); }
function pk() { return (s: string, f: (x: string) => number) => f(s); }
function pick2() { return (n: number, f: (x: number, y: string) => string) => f(n, "s"); }
function pickA() { return (xs: number[], f: (x: number) => number) => xs.map(f); }
class K { get() { return (n: number, f: (x: number) => number) => f(n); } }
function user() { const op = pick(); return op(1, (x) => x + 1); }
function sel(c: boolean) { return (c ? pick() : pick())(1, (x) => x + 1); }
const op = pick();
const k = new K();
console.log(pick()(1, (x) => x + 1), pickF()((x) => x + 1), op(2, (x) => x * 2));
console.log(user(), sel(true), sel(false), pk()("abc", (x) => x.length));
console.log(((n: number, f: (x: number) => number) => f(n))(1, (x) => x + 1), k.get()(3, (x) => x - 1));
console.log(pick()(2, (y) => y * 3), pick()(3, function (z) { return z - 1; }));
console.log(pick2()(1, (x, y) => y + x), pickA()([1, 2], (x) => x + 1).join(","));
