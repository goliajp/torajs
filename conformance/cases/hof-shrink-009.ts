// find over string[] whose predicate shortens the array: cut indices read undefined
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const r = xs.find((v) => { seen = seen + String(v) + ","; if (v === "v1") xs.push("x"); return false; });
console.log(seen, xs.length, r);
