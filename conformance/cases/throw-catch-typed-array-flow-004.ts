// a `catch (e: number[])` binding holds the thrown array itself; Array.of copies handed to a number[] parameter
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
function tot2(z: number, a: number[]): number { return z + tot(a); }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { const c = Array.of(...e); console.log(tot(c), tot2(0 + 0, Array.of(...e))); }
}
run([7, 8, 9]);
