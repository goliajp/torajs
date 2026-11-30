// An array-held generic function next to a number[] mapped by a named
// typed callback, with no any alias writing into the array.
type N = { n: number };
function idm<T>(x: T, y: N): number { return y.n + 1 }
const hs = [idm];
function show(v: number): string { return "<" + String(v) + ">" }
const d: number[] = [1, 2, 3];
console.log(d.map(show).join(","));
console.log(hs[0](5, { n: 6 }), idm(2, { n: 7 }));
