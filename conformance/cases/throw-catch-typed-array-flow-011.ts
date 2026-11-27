// a `catch (e: number[])` binding holds the thrown array itself; stored in a number[][] and read back
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { const outer: number[][] = []; outer.push(e); const r = tot(outer[0]); console.log(r); }
}
run([7, 8, 9]);
