// spreading a number[] whose elements the any side holds builds a
// boxed array; a typed parameter it reaches reads those boxes
function tot(a: number[]): number { let s = 0; for (let i = 0; i < a.length; i++) s += a[i]; return s; }
function run(): void {
  const a = [7, 8, 9];
  const h: any = a;
  h.push(1.5);
  const c = [...a];
  console.log(tot(c));
}
run();
