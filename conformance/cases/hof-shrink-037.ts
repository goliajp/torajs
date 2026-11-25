// Array.from over number[] whose mapping function sets the source length directly
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
const ys = Array.from(xs, (v) => { seen = seen + v + ","; if (v === 2) xs.length = 1; return v; });
console.log(seen, xs.length, ys.length, ys.join("+"));
