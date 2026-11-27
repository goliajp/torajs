// a `catch (e: number[])` binding holds the thrown array itself; a fraction copied into a number[] slot
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) { const t: number[] = [0, 0, 0]; t[0] = e[0]; console.log(t[0], t[1]); }
}
run([1.5, 2.5, -4]);
