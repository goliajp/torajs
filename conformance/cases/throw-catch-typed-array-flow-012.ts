// a `catch (e: number[])` binding holds the thrown array itself; its fractions pushed into a number[]
function run(xs: number[]): void {
  try { throw xs; } catch (e: number[]) {
    const out: number[] = [0]; out.push(...e); let s = 0; for (let i = 0; i < out.length; i++) s += out[i]; console.log("push", out.length, s);
  }
}
run([1.5, 2.5, -4]);
