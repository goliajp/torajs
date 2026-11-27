// a top-level object pattern whose default joins two bindings takes its own reference
interface I { v: number }
const sel = process.argv.length < 99;
let a: I = { v: 1 };
let b: I = { v: 3 };
const o: { p?: I } = {};
const { p = sel ? a : b } = o;
a = { v: 9 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return p.v; }
console.log(use(), junk.length);
