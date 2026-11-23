let xs: number[] = [61, 62, 63, 64, 65, 66];
let s = 0;
for (let i = 0; i < xs.length; i++) {
  if (i === 2) {
    [xs] = [[1, 2]];
  }
  const v = xs[i];
  s += v === undefined ? 1000 : v;
}
console.log(s, xs.length);

let ys: number[] = [71, 72, 73, 74, 75, 76];
function rebind(): void {
  for (ys of [[7]]) {
  }
}
let t = 0;
for (let j = 0; j < ys.length; j++) {
  if (j === 3) rebind();
  const v = ys[j];
  t += v === undefined ? 1000 : v;
}
console.log(t, ys.length);

let zs: number[] = [81, 82, 83, 84];
let u = 0;
for (let k = 0; k < zs.length; k++) {
  if (k === 1) ({ zs } = { zs: [5] });
  const v = zs[k];
  u += v === undefined ? 1000 : v;
}
console.log(u, zs.length);
