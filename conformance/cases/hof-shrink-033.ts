// flatMap over string[] whose callback sets the source length directly
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const ys = xs.flatMap((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.length = 1; return [v]; });
console.log(seen, xs.length, ys.length, ys.join("+"));
