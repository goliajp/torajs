const xs: number[] = [21, 22, 23, 24, 25, 26, 27, 28];
Math.floor = (x: number): number => {
  xs.length = 2;
  return x;
};
let s = 0;
for (let i = 0; i < xs.length; i++) {
  const f = Math.floor(i);
  const v = xs[i];
  s += v === undefined ? 1000 : v + f;
}
console.log(s, xs.length);
