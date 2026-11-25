// for-of over a number array whose body sets its length
const xs: number[] = [1, 2, 3, 4, 5];
let seen = "";
for (const v of xs) { seen = seen + v + ","; if (v === 2) xs.length = 1; }
console.log(seen, xs.length);
