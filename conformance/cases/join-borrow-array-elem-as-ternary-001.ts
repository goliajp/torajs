// an array literal element holding a cast join over two bindings takes its own reference
interface I { v: number }
const sel = process.argv.length < 99;
let a: I = { v: 1 };
let b: I = { v: 3 };
const xs: I[] = [(sel ? a : b) as I];
a = { v: 9 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return xs[0].v; }
console.log(use(), junk.length);
