const xs: number[] = [1, 2, 3, 4, 5, 6, 7, 8];
let a = 0;
for (let i = 0; i < xs.length; i++) {
  switch (i) {
    case 3:
      xs.pop();
      xs.pop();
      xs.pop();
      xs.pop();
    case 4:
      a += 10;
  }
  a += xs[i] ?? 100;
}
console.log(a, xs.length);

const ys: number[] = [1, 2, 3, 4, 5, 6, 7, 8];
let b = 0;
for (let i = 0; i < ys.length; i++) {
  try {
    if (i === 2) throw new Error("x");
  } catch (e) {
    ys.length = 3;
  } finally {
    b += ys[i] ?? 100;
  }
}
console.log(b, ys.length);

function* gen(zs: number[]): Generator<number> {
  for (let i = 0; i < zs.length; i++) {
    yield i;
    yield zs[i] ?? -1;
  }
}
const zs: number[] = [9, 8, 7, 6, 5];
const got: number[] = [];
for (const v of gen(zs)) {
  got.push(v);
  if (v === 2) zs.length = 2;
}
console.log(got.join(","));
