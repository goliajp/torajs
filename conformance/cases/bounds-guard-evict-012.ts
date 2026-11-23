const xs: number[] = [1, 2, 3];
let i = 0;
let s = 0;
function f(d: boolean): void {
  while (i < xs.length) {
    if (d) f(false);
    s += xs[i];
    i++;
  }
}
f(true);
console.log(s, i);

const ys: number[] = [5, 6, 7, 8];
let k = 0;
let t = 0;
function g(d: number): void {
  for (; k < ys.length; k++) {
    if (d > 0) g(d - 1);
    t += ys[k] === undefined ? 1000 : ys[k];
  }
}
g(2);
console.log(t, k);
