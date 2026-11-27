// a top-level binding annotated with an interface takes a ternary over two layouts on every iteration
interface I { v: number }
let a = { v: 1, w: 2 };
let b = { v: 3 };
const sel = process.argv.length < 99;
const s: I = sel ? a : b;
function use(): number { return s.v; }
let bad = 0;
for (let i = 0; i < 200000; i++) {
  a = { v: i + 5, w: i };
  if (use() !== 1) bad++;
}
console.log(bad, a.v);
