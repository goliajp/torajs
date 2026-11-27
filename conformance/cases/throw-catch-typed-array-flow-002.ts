// a `catch (e: number[])` binding holds the thrown array itself; spread into Math.min, then Math.max
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { console.log(Math.min(...e), Math.max(...e)); }
}
run([7, 8, 9]);
