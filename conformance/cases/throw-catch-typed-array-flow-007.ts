// a `catch (e: number[])` binding holds the thrown array itself; an object field read inside a function
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { const o = { v: e }; const r = tot(o.v); console.log(r); }
}
run([7, 8, 9]);
