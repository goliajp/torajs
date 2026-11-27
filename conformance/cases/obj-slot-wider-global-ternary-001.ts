// a top-level binding annotated with an interface takes a ternary over objects of two layouts
interface I { v: number }
let a = { v: 1, w: 2 };
let b = { v: 3 };
const sel = process.argv.length < 99;
const s: I = sel ? a : b;
a = { v: 9, w: 0 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
