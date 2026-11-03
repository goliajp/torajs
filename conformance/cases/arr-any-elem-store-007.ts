// an array of numbers that takes an `any` element and is then handed
// to a `number[]` parameter of an object literal method, a local arrow,
// an immediately called arrow, a callback parameter, or pushed into a
// `number[][]`: the program still runs
const v: any = 3;
const a = [1, 2];
a.push(v);
const o = {
  f(xs: number[]) {
    return xs[2] * 2;
  },
  g: (xs: number[]) => xs.length,
};
console.log(o.f(a), o.g(a));
function outer(w: any) {
  const d = [1, 2];
  d.push(w);
  const g = (xs: number[]) => xs[2] + 1;
  return g(d);
}
console.log(outer(4));
console.log(((xs: number[]) => xs[2])(a));
function withCb(cb: (xs: number[]) => number) {
  return cb(a);
}
console.log(withCb((xs) => xs[2] + 10));
const grid: number[][] = [];
grid.push(a);
console.log(grid[0][2], grid.length);
