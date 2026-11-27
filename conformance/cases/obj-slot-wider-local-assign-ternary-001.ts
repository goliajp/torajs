// assigning a ternary over two object layouts to a local annotated with an interface
interface I { v: number }
function run(sel: boolean): number {
  let a = { v: 1, w: 2 };
  let b = { v: 3 };
  let s: I = { v: 7 };
  s = sel ? a : b;
  a = { v: 9, w: 0 };
  let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
  return s.v + junk.length;
}
console.log(run(process.argv.length < 99));
