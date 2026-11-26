// for-of over a string array whose body pops from it
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
for (const v of xs) { seen = seen + v + "|" + v.length + ","; if (v === "v1") { xs.pop(); xs.pop(); xs.pop(); } }
console.log(seen, xs.length);
