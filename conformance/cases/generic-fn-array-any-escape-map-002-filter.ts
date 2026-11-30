// The escaped number[] next to an array-held generic function, iterated
// by two named typed callbacks and an arrow callback.
type N = { n: number };
function idm<T>(x: T, y: N): number { return y.n + 1 }
const hs = [idm];
function show(v: number): string { return typeof v + ":" + String(v) }
function keep(v: number): boolean { return typeof v === "number" }
const d = [1, 2, 3];
const u: any = d;
u[1] = "s";
console.log(d.map(show).join(","), d.filter(keep).length);
console.log(d.map(v => typeof v).join(","));
console.log(hs[0](5, { n: 6 }), idm(2, { n: 7 }));
