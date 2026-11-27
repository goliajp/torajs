// a function-local array literal element that is a join over two bindings takes its own reference
interface I { v: number }
function run(sel: boolean): number {
  let a: I = { v: 1 };
  let b: I = { v: 3 };
  const xs: I[] = [sel ? a : b];
  a = { v: 9 };
  let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
  return xs[0].v + junk.length;
}
console.log(run(process.argv.length < 99));
