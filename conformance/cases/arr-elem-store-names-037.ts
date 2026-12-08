// undefined stored by splice into an unannotated number array in a loop, then every element read back
const xs = [1, 2];
for (let i = 0; i < 6; i++) {
  if (i % 2 === 0) xs.splice(1, 0, undefined);
  else xs.splice(xs.length, 0, i * 10);
}
let u = 0;
let s = 0;
for (let i = 0; i < xs.length; i++) {
  const v = xs[i];
  if (v === undefined) u++;
  else s += v;
}
console.log(xs.length, u, s, JSON.stringify(xs), String(xs[2]), typeof xs[3]);
