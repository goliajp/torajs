// filter over string[] whose predicate shortens the array through a replaced push
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const r = xs.filter((v) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); return true; });
console.log(seen, xs.length, r.length, r.join("+"));
