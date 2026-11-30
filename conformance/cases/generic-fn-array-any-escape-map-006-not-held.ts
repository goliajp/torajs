// The escaped number[] mapped by a named typed callback, next to a
// generic function that is only called, never stored in an array.
type N = { n: number };
function idm<T>(x: T, y: N): number { return y.n + 1 }
function show(v: number): string { return typeof v + ":" + String(v) }
const d = [1, 2, 3];
const u: any = d;
u[1] = "s";
console.log(d.map(show).join(","));
console.log(idm(5, { n: 6 }), idm(2, { n: 7 }));
