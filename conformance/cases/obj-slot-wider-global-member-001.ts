// a top-level binding annotated with an interface takes a field read of a wider object layout
interface I { v: number }
let box = { a: { v: 1, w: 2 } };
const s: I = box.a;
box.a = { v: 9, w: 0 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
