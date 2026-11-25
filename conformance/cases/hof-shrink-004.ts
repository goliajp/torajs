// reduce over string[] whose reducer shortens the array through a replaced push
function cut(a: string[]): void { a.length = 1; }
Array.prototype.push = function (this: string[]): number { cut(this); return 0; };
const xs: string[] = [];
for (let i = 0; i < 5; i++) { xs[i] = "v" + i; }
let seen = "";
const acc = xs.reduce((p: string, v: string) => { seen = seen + v + "|" + v.length + ","; if (v === "v1") xs.push("x"); return p + v; }, "");
console.log(seen, xs.length, acc);
