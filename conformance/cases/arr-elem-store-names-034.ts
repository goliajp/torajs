// undefined stored by fill and with into a (number | undefined)[] reads back as undefined
const xs: (number | undefined)[] = [1, 2, 3];
xs.fill(undefined, 1);
const zs: (number | undefined)[] = [1, 2, 3];
const ys: (number | undefined)[] = zs.with(0, undefined);
let u = 0;
for (const v of xs) if (v === undefined) u++;
console.log(xs.length, u, xs[1] === undefined, typeof xs[2], ys[0] === undefined, String(ys[0]));
