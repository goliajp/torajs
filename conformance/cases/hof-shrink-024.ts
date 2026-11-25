// forEach whose callback sets the source length directly
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
xs.forEach((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.length = 1; });
console.log(seen, xs.length);
