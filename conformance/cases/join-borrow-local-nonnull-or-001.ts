// a local binding initialized with a non-null asserted `a || b` takes its own reference
interface I { v: number }
function run(): number {
  let a: I = { v: 1 };
  let b: I = { v: 3 };
  const s: I = (a || b)!;
  a = { v: 9 };
  let junk: { v: number; w: number }[] = [];
for (let i = 0; i < 64; i++) junk.push({ v: 1000 + i, w: i });
  return s.v + junk.length;
}
console.log(run());
