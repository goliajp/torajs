// map over string[] whose callback shortens the array through a replaced push
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const ys = xs.map((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); return v + "m"; });
console.log(seen, xs.length, ys.length, ys.join("+"));
