// a top-level binding typed interface or null takes a binding of a wider object layout
interface I { v: number }
let a = { v: 1, w: 2 };
let b = { v: 3 };
const sel = process.argv.length < 99;
const s: I | null = a;
a = { v: 9, w: 0 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s === null ? -1 : s.v; }
console.log(use(), junk.length);
