// `out.push(...ys)` with fractions, written inside the bodies of
// try, catch, finally, for-of and switch statements
function sum(out: number[]): number { let s = 0; for (let i = 0; i < out.length; i++) s += out[i]; return s; }
function inCatch(ys: number[]): void {
  try { throw 1; } catch (x) { const out: number[] = [0]; out.push(...ys); console.log("catch", out.length, sum(out)); }
}
function inTry(ys: number[]): void {
  try { const out: number[] = [0]; out.push(...ys); console.log("try", out.length, sum(out)); } catch (x) { console.log("caught"); }
}
function inFinally(ys: number[]): void {
  try { console.log("body"); } finally { const out: number[] = [0]; out.push(...ys); console.log("finally", out.length, sum(out)); }
}
function inForOf(ys: number[]): void {
  const out: number[] = [0];
  for (const k of [1, 2]) { out.push(...ys); }
  console.log("forof", out.length, sum(out));
}
function inSwitch(ys: number[], k: number): void {
  const out: number[] = [0];
  switch (k) { case 1: out.push(...ys); break; default: out.push(9); }
  console.log("switch", out.length, sum(out));
}
const ys = [1.5, 2.5, -4];
inCatch(ys);
inTry(ys);
inFinally(ys);
inForOf(ys);
inSwitch(ys, 1);
inSwitch(ys, 2);
