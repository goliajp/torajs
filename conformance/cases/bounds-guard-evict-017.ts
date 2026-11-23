const xs: number[] = [1, 2, 3, 4, 5, 6, 7, 8];
const cut = (): number => {
  xs.length = 3;
  return 0;
};
const read = (k: number): number => xs[k];
let a = 0;
for (let i = 0; i < xs.length; i++) a += i === 4 ? cut() + (xs[i] ?? 100) : xs[i];
console.log(a, xs.length);

const ys: number[] = [1, 2, 3, 4, 5, 6, 7, 8];
let b = 0;
for (let i = 0; i < ys.length; i++) {
  const ok = i === 4 && (ys.splice(2), true);
  b += ok || i > 4 ? (ys[i] ?? 100) : ys[i];
}
console.log(b, ys.length);

const zs: number[] = [1, 2, 3, 4, 5, 6, 7, 8];
let c = 0;
for (let i = 0; i < zs.length; i++) {
  for (let j = 0; j < (i === 5 ? (zs.length = 2) : 1); j++) {}
  c += zs[i] ?? 100;
}
console.log(c, zs.length, read(1));
