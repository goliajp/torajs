// A generic function held in an array, next to a typed number[] that
// escapes through an any alias and is mapped by a named typed callback.
// The callback sees the element the alias wrote, and the generic
// function stays callable both through the array and by name.
type N = { n: number };
function idm<T>(x: T, y: N): number { return y.n + 1 }
const hs = [idm];
function show(v: number): string { return typeof v + ":" + String(v) }
const d = [1, 2, 3];
const u: any = d;
u[1] = "s";
console.log(d.map(show).join(","));
console.log(hs[0](5, { n: 6 }), idm(2, { n: 7 }));
