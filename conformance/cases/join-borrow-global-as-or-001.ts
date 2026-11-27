// a top-level binding initialized with a cast `a || b` over two bindings takes its own reference
interface I { v: number }
let a: I = { v: 1 };
let b: I = { v: 3 };
const s: I = (a || b) as I;
a = { v: 9 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
