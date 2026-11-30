// An array-held generic function next to an any[] that escapes through
// an any alias and is mapped by a named callback taking any.
type N = { n: number };
function idm<T>(x: T, y: N): number { return y.n + 1 }
const hs = [idm];
function show(v: any): string { return "<" + String(v) + ">" }
const d: any[] = [1, 2, 3];
const u: any = d;
u[1] = "s";
console.log(d.map(show).join(","));
console.log(hs[0](5, { n: 6 }), idm(2, { n: 7 }));
