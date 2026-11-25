// for-of over a string array whose body shortens it through a replaced push
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
for (const v of xs) { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); }
console.log(seen, xs.length);
