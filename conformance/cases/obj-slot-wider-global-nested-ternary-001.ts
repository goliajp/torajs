// a top-level binding annotated with an interface takes a nested ternary over three object layouts
interface I { v: number }
let a = { v: 1, w: 2 };
let b = { v: 3 };
const sel = process.argv.length < 99;
let c = { v: 5, z: 'q' + process.argv.length };
const n = process.argv.length;
const s: I = n > 90 ? c : n > 80 ? b : a;
a = { v: 9, w: 0 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
