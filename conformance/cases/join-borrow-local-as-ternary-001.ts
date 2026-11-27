// a local binding initialized with a cast ternary over two bindings takes its own reference
interface I { v: number }
function run(sel: boolean): number {
  let a: I = { v: 1 };
  let b: I = { v: 3 };
  const s: I = (sel ? a : b) as I;
  a = { v: 9 };
  let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
  return s.v + junk.length;
}
console.log(run(process.argv.length < 99));
