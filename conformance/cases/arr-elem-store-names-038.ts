// undefined stored by fill into an unannotated number array in a loop, then every element read back
const xs = [1, 2, 3, 4, 5, 6, 7, 8];
for (let i = 0; i < 4; i++) {
  xs.fill(undefined, i * 2, i * 2 + 1);
  xs[i * 2 + 1] = i * 10;
}
let u = 0;
let s = 0;
for (let i = 0; i < xs.length; i++) {
  const v = xs[i];
  if (v === undefined) u++;
  else s += v;
}
console.log(xs.length, u, s, JSON.stringify(xs), String(xs[2]), typeof xs[3]);
