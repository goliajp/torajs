// third-argument shapes: a call result, a number, a function name, a nested function
// that captures a local, and an arrow; each is evaluated and the parse result is unchanged
let calls = 0;
function mk(i: number): string {
  calls = calls + 1;
  return "m" + String(i) + "_tmp";
}
function fdecl(x: number): number {
  return x + 1;
}
function shapes(i: number): number {
  const a = JSON.parse("1", undefined, mk(i));
  const b = JSON.parse("2", undefined, i);
  const c = JSON.parse("3", undefined, fdecl);
  function inner(): number {
    return i + 1;
  }
  const d = JSON.parse("4", undefined, inner);
  const e = JSON.parse("5", undefined, () => i);
  return a + b + c + d + e + inner();
}
let s = 0;
for (let i = 0; i < 1000; i++) s = s + shapes(i);
console.log("s", s, "calls", calls, "fdecl", fdecl(1));
