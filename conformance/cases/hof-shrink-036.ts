// Array.from over string[] whose mapping function shortens the source through a replaced push
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const r: string[] = Array.from(xs, (v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); return v; });
console.log(seen, xs.length, r.length, r.join("+"));
