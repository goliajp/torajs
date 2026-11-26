// for-of over a number array whose body appends to it
const xs: number[] = [1, 2, 3];
let seen = "";
for (const v of xs) { seen = seen + v + ","; if (v === 2) xs.push(9); }
console.log(seen, xs.length);
