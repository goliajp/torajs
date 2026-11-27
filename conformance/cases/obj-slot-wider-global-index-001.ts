// a top-level binding annotated with an interface takes an element read of a wider object layout
interface I { v: number }
let arr = [{ v: 1, w: 2 }];
const s: I = arr[0];
arr[0] = { v: 9, w: 0 };
let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
function use(): number { return s.v; }
console.log(use(), junk.length);
