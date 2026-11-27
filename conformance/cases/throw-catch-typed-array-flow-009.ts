// a `catch (e: number[])` binding holds the thrown array itself; handed to a parameter that only serializes it
function show(a: number[]): void { const r = JSON.stringify(a); console.log(r); }
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { show(e); }
}
run([7, 8, 9]);
