// a `catch (e: number[])` binding holds the thrown array itself; a spread copy handed to a number[] parameter
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { const c = [...e]; const r = tot(c); console.log(r); }
}
run([7, 8, 9]);
