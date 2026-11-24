// forEach over string[] where the replaced push shortens this directly
Array.prototype.push = function (this: string[]): number { this.length = 1; return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
xs.forEach((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); });
console.log(seen, xs.length);
