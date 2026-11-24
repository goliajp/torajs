(Array.prototype as any).push = function (this: number[]): number { this.length = 1; return 0; };
function sum(ys: number[]): number {
  let s = 0;
  for (let i = 0; i < ys.length; i++) { if (i === 2) ys.push(9); s = s + ys[i] * 10; }
  return s;
}
const xs: number[] = [1, 2, 3, 4, 5];
console.log(sum(xs), xs.length);
