// forEach over string[] whose callback calls a replaced push that shortens the array through this
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
xs.forEach((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); });
console.log(seen, xs.length);
