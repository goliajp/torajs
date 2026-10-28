// an array literal of function values (direct calls answering a function,
// arrows) holds closure cells, which every reader of the array loads
type F = (x: number) => number;
function inc(x: number): number { return x + 1; }
function dbl(x: number): number { return x * 2; }
function pick(b: boolean): F { return b ? inc : dbl; }
const apply = (f: F): number => f(10);
const fs = [pick(true), pick(false)];
console.log(fs.map(apply).join(","));
console.log(fs[0](3), fs[1](3), fs[0] === inc, fs[1] === dbl);
const out: number[] = [];
fs.forEach((f) => out.push(f(5)));
console.log(out.join(","));
function wrap(f: F): F[] { return [f, dbl]; }
console.log(wrap(pick(true)).map(apply).join(","));
const gs: F[] = [(x: number) => x + 100, pick(false)];
console.log(gs.map(apply).join(","), gs.length);
let k = 3;
const js: F[] = [pick(true), (x: number) => x - k];
console.log(js.map(apply).join(","), js.map((f) => f(1)).join(","));
