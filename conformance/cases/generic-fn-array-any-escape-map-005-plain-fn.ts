// The escaped number[] mapped by a named typed callback, next to a
// non-generic function held in an array.
type N = { n: number };
function idk(x: number, y: N): number { return y.n + x }
const hs = [idk];
function show(v: number): string { return typeof v + ":" + String(v) }
const d = [1, 2, 3];
const u: any = d;
u[1] = "s";
console.log(d.map(show).join(","));
console.log(hs[0](5, { n: 6 }), idk(2, { n: 7 }));
