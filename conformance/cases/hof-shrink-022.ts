// forEach where the push replacement goes through an any-typed prototype
function cut(a: string[]): void { a.length = 1; }
(Array.prototype as any).push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
xs.forEach((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); });
console.log(seen, xs.length);
