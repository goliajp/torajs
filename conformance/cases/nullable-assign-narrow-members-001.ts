// An assignment narrows a `T | null | undefined` binding to the members
// the stored value may hold, and an `if` whose branches both fall
// through keeps what either branch left it holding.
type Nd = { n: number };
function g(x: Nd): number { return x.n; }
function mk(): Nd { return { n: 4 }; }
function k(c: boolean): Nd | null { return c ? { n: 3 } : null; }
let m: Nd | null | undefined = undefined;
m = k(true);
if (m !== null) console.log(g(m));
m = k(false);
console.log(m === null);
function run(c: boolean): number {
  let x: Nd | null;
  if (c) x = mk(); else x = null;
  if (x !== null) return g(x);
  return 0;
}
function run2(c: boolean): number {
  let y: Nd | null | undefined = null;
  if (c) { y = mk(); }
  if (y !== null) return g(y);
  return -1;
}
function run3(c: boolean): number {
  let y: Nd | null | undefined = mk();
  if (c) { y = mk(); } else { y = null; }
  if (y !== null) return g(y);
  return -1;
}
console.log(run(true), run(false), run2(true), run2(false), run3(true), run3(false));
