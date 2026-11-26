// for-of over a string array whose body sets its length
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
for (const v of xs) { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.length = 1; }
console.log(seen, xs.length);
