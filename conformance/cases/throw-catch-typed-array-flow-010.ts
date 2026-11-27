// a `catch (e: number[])` binding holds the thrown array itself; handed to a parameter that spreads it
function show(a: number[]): void { const r = [...a]; console.log(r.length, r[0] + r[2]); }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { show(e); }
}
run([7, 8, 9]);
