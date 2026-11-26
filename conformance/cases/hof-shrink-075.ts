// for-of whose body grows the source by writing past its end
const xs: number[] = [1, 2, 3];
let seen = "";
for (const v of xs) { seen += v + ","; if (v === 2) xs[xs.length] = 7; }
console.log(seen, xs.length);
